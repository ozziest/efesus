+++
title = "Introduction"
description = "Efesus turns database tables into REST endpoints in Rust, and every one of those endpoints is written out in code."
+++

Efesus is a Rust framework for REST APIs on top of a database. You declare what each endpoint
does, the Rust compiler and the startup checks reject what does not make sense, and any route can
tell you, step by step, what it does.

> [!WARNING] Early MVP
> Efesus is not ready for production. The API will change between versions, it is not on
> crates.io yet, and it has had no security audit. Use it to explore, prototype and give feedback.

## Why Efesus

Frameworks that do a lot for you also hide a lot from you. With hidden conventions, magic folders
and runtime reflection, the code you read is not the code that runs. That hurts most at code
review, and more so now that AI agents write much of the code.

Efesus does not hide anything:

- **A route exists only if a line of your code adds it.** Table names are never pluralized, and
  query features stay closed until you open them.
- **Mistakes fail early.** A typo in a column name does not compile. Configuration mistakes stop
  the app at startup, and they are all listed at once.
- **Your data stays correct.** Every client value is converted to its column's type before any
  SQL runs, and a panic returns a 500 and rolls the transaction back.
- **Side effects are honest.** Hooks are awaited and can stop the request. An
  `after_commit_event` runs only after a successful commit.
- **No macros in your code.** Plain Rust functions and values. The only generated code is your
  schema, and it is committed and reviewable.

## A resource

This is the `users` resource of the golden project, the reference app in the repository. Its
`mod.rs` is a table of contents, with one line per endpoint:

```rust golden=src/v1/users/mod.rs#users_resource
```

It adds six endpoints under `/api/v1/users`: create, a paginated list, show, update, patch and
delete. Each one lives in its own file. This is `insert.rs`, the sign-up endpoint:

```rust golden=src/v1/users/insert.rs#users_insert
```

The declaration says _what_ the API offers. The business rules, like "an email must be
unique", live in [hooks](../03-business-logic/01-hooks-and-events.md), which are plain async
functions.

## Ask a route what it does

Every route can print the exact steps it runs:

```text title=terminal
$ cargo run -- efesus routes --explain "POST /api/v1/users"

POST /api/v1/users  v1 · users · insert → efesus::handlers::insert
  table        users (pk: id, bigint)
  transaction  yes
  steps
     1  ▸ middleware golden::middlewares::limit_signups
     2  transaction.open
     3  form.fillable           email, name, age
     4  form.validate           name: required, min(2), max(50) · age: integer, between(13, 130) · email: required, email, max(255) · column types
     5  form.timestamps         created_at, updated_at
     6  ▸ before_insert golden::v1::hooks::users::normalize_email
     7  ▸ before_insert golden::v1::hooks::users::email_must_be_unique
     8  action.insert           INSERT .. RETURNING *
     9  transaction.commit
    10  ▸ after_commit event golden::v1::hooks::users::send_welcome_email
```

This output is not hand-written documentation that can go stale. A test checks, on every
endpoint type, that the steps it prints are exactly the steps a real request runs.

## Next steps

- [Install Efesus](02-installation.md) and create your first project.
- Learn how [resources and endpoints](../02-core-concepts/01-resources-and-endpoints.md) are
  declared.
- Put your business rules in [hooks and events](../03-business-logic/01-hooks-and-events.md).
