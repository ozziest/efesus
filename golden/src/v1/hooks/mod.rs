//! Business logic. Each hook is a named async function: it takes its slot's context and returns
//! it (or an error that stops the request).

pub mod posts;
pub mod users;
