//! Relations between tables. Plain consts: they create no routes. Argument order is always
//! (name, column of this table, column of the other table).

use efesus::schema::Relation;

use crate::schema::{posts, users};

/// `posts.user_id → users.id`
pub const POST_AUTHOR: Relation = Relation::has_one("author", posts::USER_ID, users::ID);

/// `users.id ← posts.user_id`
pub const USER_POSTS: Relation = Relation::has_many("posts", users::ID, posts::USER_ID);
