+++
title = "Hooks and events"
description = "The declaration says what the API offers. Hooks say how the business behaves: plain async functions that run at a named step of an endpoint."
+++

A **hook** is a plain async function that Efesus awaits at a step of an endpoint, called a
slot. It can change the request's data or stop the request. An **event** starts at its slot and
is not awaited.

## Signatures

Hooks and events are named functions, never closures, so they show up by name in `--explain`
and you can unit test them. A hook returns its context, changed or not, or an error that stops
the request.

```rust golden=src/v1/hooks/users.rs#normalize_email
```

```rust golden=src/v1/hooks/users.rs#email_must_be_unique
```

An event returns a `TaskResult`. It gets a copy of the context, and its `db` is the connection
pool, never the request's transaction:

```rust golden=src/v1/hooks/users.rs#send_welcome_email
```

You attach them on the endpoint, in the order they should run:

```rust
.add(insert()
    .before_insert_hook(hooks::users::normalize_email)
    .before_insert_hook(hooks::users::email_must_be_unique)
    .after_commit_event(hooks::users::send_welcome_email))
```

## Hooks, events and commit events

| Kind | Method | Runs | Can stop the request | When the request is rolled back |
|---|---|---|---|---|
| Hook | `*_hook(f)` | at its slot, awaited | yes, by returning `Err` | – |
| Event | `*_event(f)` | starts at its slot | no | it still ran |
| Commit event | `.after_commit_event(f)` | after a successful commit | no | it never runs |

> [!IMPORTANT] Rule
> Anything that cannot be undone, such as mail, SMS, a webhook or a payment, goes in
> `after_commit_event`. A plain `*_event` is for logs and metrics only.

Entries in a slot run in the order you add them. If a hook fails, the later hooks and events in
that slot do not start. Errors and panics inside an event are logged and never reach the client.

> [!WARNING]
> Events live in memory, so a crash can lose one. Work that must survive a crash needs an outbox
> table, which Efesus does not provide.

## Slots and context types

Each slot gets a context type with the fields that exist at that point of the request. Every
context also has `req`, `db`, `state` and `endpoint`.

| Endpoint | Slot | Context | Extra fields |
|---|---|---|---|
| insert | `before_insert` | `BeforeInsert` | `form` |
| insert | `after_insert` | `AfterInsert` | `form`, `item` |
| paginate, list_all | `before_query` | `ListQuery` | `query`, `page`, `conditions` |
| show | `before_query` | `ShowQuery` | `query`, `conditions` |
| update, patch, delete | `before_query` | `ItemQuery` | `query` |
| update, patch, delete | `after_query` | `FoundItem` | `query`, `item` |
| update | `before_update` / `after_update` | `BeforeUpdate` / `AfterUpdate` | `item`, `form` |
| delete | `before_delete` / `after_delete` | `BeforeDelete` / `AfterDelete` | `item` |

A hook attached to the wrong slot does not compile: `before_insert_hook` only accepts a function
that takes a `BeforeInsert`.

## What a hook returns

| Return | Response | Transaction |
|---|---|---|
| `Ok(ctx)` | the request continues | – |
| `Err(ApiError::bad_request(..).into())` | that status and `{"error": ".."}` | rolled back |
| `Err(Halt::respond(response))` | exactly that response | committed if the status is below 400 |
| a database error, `Halt::internal(..)` or a panic | `500`, the details are logged | rolled back |

## Unit-testing a hook

A hook is a plain function, so you test it without HTTP and without a database. Every context
type has a `test(..)` constructor:

```rust golden=src/v1/hooks/users.rs#hook_unit_test
```

The database connects only if the hook runs a query.

## See also

- [Resources and endpoints](../02-core-concepts/01-resources-and-endpoints.md), where hooks are
  attached.
- [Introduction](../01-getting-started/01-introduction.md#ask-a-route-what-it-does): how
  `--explain` shows every hook of a route in order.
