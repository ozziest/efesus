# Efesus

**REST APIs you can read, review and trust.** Efesus turns your database tables into REST
endpoints in Rust, and every one of those endpoints is written out in code.

> ⚠️ **Efesus is not production-ready.** It is an early MVP. See [Project status](#project-status)
> before you build anything real on it.

---

Frameworks that do a lot for you also hide a lot from you. With hidden conventions, magic folders
and runtime reflection, the code you read is not the code that runs. That hurts most at code
review, and more so now that AI agents write much of the code.

Efesus does not hide anything. You declare what each endpoint does, and the Rust compiler and Efesus's
startup checks reject what does not make sense. Any route can tell you, step by step, what it
does.

## Five endpoints in fifteen lines

```rust
pub fn resource() -> Resource {
    Resource::new("users", &users::TABLE)
        .add(insert()
            .transaction()
            .fillable([users::EMAIL, users::NAME, users::AGE])
            .validate(rules::user())
            .timestamps(users::CREATED_AT, users::UPDATED_AT)
            .before_insert_hook(hooks::users::email_must_be_unique)
            .after_commit_event(hooks::users::send_welcome_email))
        .add(paginate().per_page(PerPage { default: 10, min: 1, max: 100 }))
        .add(show())
        .add(update().fillable([users::NAME, users::AGE]).touch(users::UPDATED_AT))
        .add(delete())
}
```

This gives you `POST`, `GET` (paginated), `GET /{id}`, `PUT /{id}` and `DELETE /{id}` on
`/api/v1/users`. Each endpoint has mass-assignment protection, validation, type-checked input,
timestamps and a transaction. The welcome email goes out only after the row is committed.

The declaration describes the API, and hooks hold the business rules. A hook is a plain async
function:

```rust
pub async fn email_must_be_unique(ctx: BeforeInsert) -> HookResult<BeforeInsert> {
    let mut query = SelectQuery::new(&users::TABLE);
    query.where_eq(users::EMAIL, ctx.form.require_str(users::EMAIL)?)?;
    if ctx.db.exists(&query).await? {
        return Err(ApiError::bad_request("The email is already in use.").into());
    }
    Ok(ctx)
}
```

## Ask any route what it does

```
$ cargo run -- efesus routes --explain "POST /api/v1/users"

POST /api/v1/users  v1 · users · insert → efesus::handlers::insert
  table        users (pk: id, bigint)
  transaction  yes
  steps
     1  transaction.open
     2  form.fillable           email, name, age
     3  form.validate           name: required, min(2), max(50) · age: integer, between(13, 130) · email: required, email, max(255) · column types
     4  form.timestamps         created_at, updated_at
     5  ▸ before_insert golden::v1::hooks::users::normalize_email
     6  ▸ before_insert golden::v1::hooks::users::email_must_be_unique
     7  action.insert           INSERT .. RETURNING *
     8  transaction.commit
     9  ▸ after_commit event golden::v1::hooks::users::send_welcome_email
```

This output is not hand-written documentation that can go stale. A test in Efesus checks, on every
endpoint type, that the steps it prints are exactly the steps a real request runs.

## Why Efesus

- **Explicit.**
  - A route exists only if a line of your code adds it.
  - Table names are never pluralized or re-cased.
  - Query features stay closed until you open them.
- **Mistakes fail early.**
  - A typo in a column name does not compile.
  - Neither does a hook attached to the wrong step, nor a service missing from your app state.
  - Configuration mistakes stop the app at startup and are all listed at once.
- **Your data stays correct.**
  - Each client value is converted to its column's type before any SQL runs.
  - SQL is built only from generated schema constants.
  - A panic returns a 500 and rolls the transaction back.
  - Efesus returns an error instead of guessing, for example when the database no longer matches
    the generated schema.
- **Side effects are honest.**
  - Hooks are awaited and can stop the request.
  - Events run alongside the request.
  - `after_commit_event` runs only after a successful commit.
- **Made for AI-assisted teams.**
  - Every feature has one way to be written.
  - [`LLM.md`](LLM.md) gives coding agents the whole API, and lists what does not exist so they
    do not invent it.
- **No macros in your code.** Plain Rust functions and values. The only generated code is your
  schema, from `efesus schema pull`, and it is committed and reviewable.

## Project status

Efesus is **not ready for production**. In plain terms:

- **Features are missing.** There is no built-in authentication (you write it as a middleware),
  no cache, no search and no `upsert`. See the roadmap below.
- **The API will change.** Names and signatures may break between versions with no migration path.
- **It is not published** to crates.io, has no versioned releases, and has had no security audit or
  performance benchmarks.
- **It runs on SQLite and PostgreSQL only.** MySQL is planned.

The core is tested: every integration test runs against both SQLite and PostgreSQL. Use Efesus to
explore, prototype and give feedback, but don't run anything important on it yet.

### Roadmap

| Phase | Scope | Status |
|---|---|---|
| **0. Foundation** | `efesus schema pull`, tables and columns, the `App` / `Version` / `Resource` skeleton, router, errors, startup checks, `--explain` | ✅ Done |
| **1. Core CRUD** | `insert`, `paginate`, `list_all`, `show`, `update`, `patch`, `delete`, `force_delete`; forms, fillable, validation, timestamps, soft delete, nested resources, transactions, hooks, events, middleware, typed state, views | ✅ Done |
| **2. Query language** | `fields`, `sort`, `per_page`, `q` filters (every operator, related filters, AND/OR), `trashed`, includes (`with`), `check_references` | ✅ Done |
| **3. Ecosystem** | i18n, OpenAPI and a docs UI, rate limits, custom routes, test helpers, `x-efesus-steps`, `LLM.md`, file uploads, `efesus new`, `efesus relations suggest` | 🟡 Done, except a shared (Redis) rate limit store and raw SQL (`ctx.db.raw`) |
| **4. Advanced** | Cache, search, `upsert`, MySQL, a published crate | ⏳ Planned |

At the end of every phase, the golden project is updated. Code samples on the documentation
website come from the golden project, so they compile with it.

## Quick start

You need stable Rust and Docker; Docker runs PostgreSQL for the tests.

```bash
git clone https://github.com/ozziest/efesus && cd efesus
docker compose up -d                 # PostgreSQL on port 55432
cargo test --workspace               # runs every test on SQLite and PostgreSQL

cd golden                            # the reference project: a small blog API
export DATABASE_URL=sqlite://golden.db
cargo run -- migrate
cargo run                            # http://localhost:3000 (APP_PORT to change)
```

```bash
curl -X POST localhost:3000/api/v1/users \
     -H 'content-type: application/json' \
     -d '{"email":"ada@example.com","name":"Ada"}'
curl localhost:3000/api/v1/users
```

No Docker? `EFESUS_SKIP_POSTGRES=1 cargo test --workspace` runs the SQLite half.

## How you work with Efesus

1. Write a migration in plain SQL. Efesus has no migration tool; use the one you like.
2. Run `efesus schema pull` to generate `src/schema/*.rs` from the database, then review the diff.
3. Declare resources and endpoints, and put business rules in hooks.
4. Run `cargo run -- efesus routes --explain "<METHOD> <path>"` to check a route's flow.
5. Run `efesus schema check` in CI; it fails when the code and the database drift apart.

## Repository

| Path | What it is |
|---|---|
| [`crates/efesus`](crates/efesus) | The framework |
| [`crates/efesus-cli`](crates/efesus-cli) | The `efesus` command: `schema pull`, `schema check`, `routes` |
| [`golden`](golden) | The reference project. Copy patterns from here. |
| [`website`](website) | The documentation website: Markdown pages, theme and settings |
| [`crates/efesus-docs`](crates/efesus-docs) | Builds the website: `cargo run -p efesus-docs` (or `-- serve`) |
| [`LLM.md`](LLM.md) | The complete usage guide, written for AI coding agents and readable by humans |

## Background

Efesus grows out of [Axe API](https://github.com/axe-api/axe-api), a Node.js framework by the same
author. It keeps the core idea of turning a database schema into a REST API with very little code.
It drops the magic: auto-discovery, naming conventions and implicit behavior.

## License

[MIT](LICENSE)
