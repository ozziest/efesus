# Rex API

Rex is a Rust framework that publishes your database tables as REST resources. Nothing happens
unless you write it: Rex does not scan folders, derive names, inspect your code at runtime, or
need macros in your code.

> **Status:** early MVP. Rex can insert, list in pages, show, update and delete records on SQLite
> and PostgreSQL. More features are planned.

## What it looks like

```rust
pub fn resource() -> Resource {
    Resource::new("users", &users::TABLE)
        .add(insert()
            .transaction()
            .fillable([users::EMAIL, users::NAME])
            .validate(Rules::new().field(users::EMAIL, [required(), email()]))
            .timestamps(users::CREATED_AT, users::UPDATED_AT)
            .before_insert_hook(hooks::users::email_must_be_unique)
            .after_commit_event(hooks::users::send_welcome_email))
        .add(paginate().per_page(PerPage { default: 10, min: 1, max: 100 }))
        .add(show())
        .add(update().fillable([users::NAME]).touch(users::UPDATED_AT))
        .add(delete())
}
```

The API contract lives in these declaration lines, and the business logic lives in ordinary
async functions called hooks:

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

`rex schema pull` generates the `users::TABLE`, `users::EMAIL`, … constants from your database.
To see exactly what a route does, ask the app:

```
$ cargo run -- rex routes --explain "POST /api/v1/users"
     1  transaction.open
     2  form.fillable           email, name
     3  form.validate           email: required, email · column types
     ...
```

## Highlights

- **Checked by the compiler:**
  - A misspelled column does not compile.
  - Neither does a hook attached to the wrong step, nor a service missing from your app state.
- **Checked at startup:** `App::build()` lists every configuration error at once, before the
  server starts.
- **Safe by default:**
  - Every client value is converted to its column's type before any SQL runs.
  - SQL text comes only from the generated schema constants.
  - A panic returns a 500, rolls the transaction back, and the server keeps running.
- **Explicit side effects:**
  - Hooks are awaited and can stop the request.
  - Events start in the background and don't wait.
  - `after_commit_event` runs only after a successful commit, so a welcome email is never sent
    for a rolled-back signup.

## Quick start

You need Rust (stable) and Docker, which runs PostgreSQL for the tests.

```bash
docker compose up -d                 # PostgreSQL on port 55432
cargo test --workspace               # every integration test runs on SQLite and PostgreSQL

cd golden                            # the reference project
export DATABASE_URL=sqlite://golden.db
cargo run -- migrate
cargo run                            # http://localhost:3000 (set APP_PORT to change)
```

```bash
curl -X POST localhost:3000/api/v1/users \
     -H 'content-type: application/json' \
     -d '{"email":"ada@example.com","name":"Ada"}'
curl localhost:3000/api/v1/users
```

If you have no Docker, run the SQLite tests only with `REX_SKIP_POSTGRES=1 cargo test --workspace`.

## Repository layout

| Path                                           | What it is                                                            |
| ---------------------------------------------- | --------------------------------------------------------------------- |
| [`crates/rex`](crates/rex)                     | The framework                                                         |
| [`crates/rex-cli`](crates/rex-cli)             | The `rex` command: `schema pull`, `schema check`, `routes`            |
| [`golden`](golden)                             | Reference project (users, posts). Copy patterns from here.            |
| [`LLM.md`](LLM.md)                             | The usage guide, written for AI coding agents (useful for humans too) |

## Workflow

1. Write a migration (plain SQL; Rex has no migration tool).
2. Run `rex schema pull` to regenerate `src/schema/*.rs`, then review the diff.
3. Declare resources and endpoints, and write hooks for the business rules.
4. Run `cargo run -- rex routes --explain "<METHOD> <path>"` to check what a route does.
5. Run `rex schema check` in CI; it fails when the generated schema and the database differ.

## License

[MIT](LICENSE)
