use super::Column;

/// `has_one` or `has_many`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelationKind {
    /// This row points at one row of the other table (`posts.user_id → users.id`).
    HasOne,
    /// Many rows of the other table point at this row (`users.id ← posts.user_id`).
    HasMany,
}

/// A link between two columns. A plain `const`; it creates no route. Argument order is always
/// (name, column of this table, column of the other table):
///
/// ```
/// use efesus::schema::{Column, ColumnType, Relation};
/// const POSTS_USER_ID: Column = Column::new("posts", "user_id", ColumnType::BigInt);
/// const USERS_ID: Column = Column::new("users", "id", ColumnType::BigInt);
///
/// pub const POST_AUTHOR: Relation = Relation::has_one("author", POSTS_USER_ID, USERS_ID);
/// pub const USER_POSTS: Relation = Relation::has_many("posts", USERS_ID, POSTS_USER_ID);
/// ```
///
/// Used by `check_references` (and later by include and related filters). `name` is used as
/// written (no case changes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Relation {
    pub name: &'static str,
    pub kind: RelationKind,
    /// The column of this table: the foreign key for `has_one`, the key for `has_many`.
    pub local: Column,
    /// The column of the other table: its key for `has_one`, its foreign key for `has_many`.
    pub remote: Column,
}

impl Relation {
    /// `posts.user_id → users.id`: `has_one("author", posts::USER_ID, users::ID)`.
    pub const fn has_one(name: &'static str, local_fk: Column, remote_key: Column) -> Self {
        Self::new(name, RelationKind::HasOne, local_fk, remote_key)
    }

    /// `users.id ← posts.user_id`: `has_many("posts", users::ID, posts::USER_ID)`.
    pub const fn has_many(name: &'static str, local_key: Column, remote_fk: Column) -> Self {
        Self::new(name, RelationKind::HasMany, local_key, remote_fk)
    }

    const fn new(name: &'static str, kind: RelationKind, local: Column, remote: Column) -> Self {
        // `const` evaluation: a bad relation stops compilation.
        assert!(!name.is_empty(), "a relation needs a name");
        Self { name, kind, local, remote }
    }

    /// `posts.user_id → users.id`
    pub fn describe(&self) -> String {
        let arrow = match self.kind {
            RelationKind::HasOne => "→",
            RelationKind::HasMany => "←",
        };
        format!("{} {arrow} {}", self.local.qualified(), self.remote.qualified())
    }
}
