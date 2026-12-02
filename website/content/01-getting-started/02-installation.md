+++
title = "Installation"
description = "Install the efesus command from a checkout of the repository and create a project that compiles."
+++

Efesus is not published on crates.io yet, so you install it from a checkout of the repository.
New projects depend on that checkout through a path dependency.

## Requirements

- Stable Rust.
- Docker, only if you want to run the framework's own tests on PostgreSQL.

Efesus runs on SQLite and PostgreSQL. MySQL is planned.

## Install the command

Clone the repository and install the `efesus` command from it:

```shell
git clone <repository-url> efesus
cd efesus
cargo install --path crates/efesus-cli
```

This puts the `efesus` binary in `~/.cargo/bin`. Keep the checkout: new projects point at it.

## Create a project

```shell
efesus new my-api
```

`efesus new` writes a project skeleton that compiles, and refuses to write into a folder that is
not empty. It prints the next steps:

```text title=terminal
created ./my-api

next:
  cd my-api
  cp .env.example .env
  efesus schema pull     # after your first migration
  cargo run
```

The skeleton depends on the checkout the command was installed from. If you move the checkout,
pass its new location:

```shell
efesus new my-api --efesus-path /path/to/efesus/crates/efesus
```

Every new project also gets a copy of `LLM.md`, the guide that coding agents read. It lists the
whole API, and what does not exist yet.

## Run it

```shell
cd my-api
cp .env.example .env
cargo run
```

The app reads `DATABASE_URL` and `APP_PORT` from `.env`. The default is SQLite
(`sqlite://app.db`) on port 3000. For PostgreSQL, set a `postgres://` URL instead.

## Your first table

Efesus has no migration tool. Write migrations in plain SQL, with the tool you like, then
generate the schema code from the live database:

1. Write and apply a migration.
2. Run `efesus schema pull`. It writes `src/schema/*.rs`. Review the diff and commit it.
3. Declare a [resource](../02-core-concepts/01-resources-and-endpoints.md) for the table.
4. Check the route with `cargo run -- efesus routes --explain "<METHOD> <path>"`.
5. Run `efesus schema check` in CI. It exits with 1 when the code and the database drift apart.

## Try the golden project

The repository contains `golden/`, a small blog API that uses every feature. It is the best
place to copy patterns from:

```shell
cd golden
export DATABASE_URL=sqlite://golden.db
cargo run -- migrate
cargo run
```

Then, from another terminal:

```shell
curl -X POST localhost:3000/api/v1/users \
     -H 'content-type: application/json' \
     -d '{"email":"ada@example.com","name":"Ada"}'
curl localhost:3000/api/v1/users
```

## Run the framework's tests

Every integration test runs on both SQLite and PostgreSQL. Docker starts PostgreSQL on port 55432:

```shell
docker compose up -d
cargo test --workspace
```

> [!NOTE]
> Without Docker, `EFESUS_SKIP_POSTGRES=1 cargo test --workspace` runs the SQLite half. The test
> output says loudly that PostgreSQL was skipped.
