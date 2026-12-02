//! A hand-written schema, as `rex schema pull` would generate it.
#![allow(dead_code)]

pub mod users {
    use rex::schema::{Column, ColumnType, Table};

    pub const TABLE: Table = Table::new("users", ID, &[ID, EMAIL, NAME, AGE, CREATED_AT, UPDATED_AT]);

    pub const ID: Column = Column::new("users", "id", ColumnType::BigInt);
    pub const EMAIL: Column = Column::new("users", "email", ColumnType::Varchar(255));
    pub const NAME: Column = Column::new("users", "name", ColumnType::Varchar(50));
    pub const AGE: Column = Column::new("users", "age", ColumnType::Integer).nullable();
    pub const CREATED_AT: Column = Column::new("users", "created_at", ColumnType::Timestamp).nullable();
    pub const UPDATED_AT: Column = Column::new("users", "updated_at", ColumnType::Timestamp).nullable();
}

pub mod posts {
    use rex::schema::{Column, ColumnType, Table};

    pub const TABLE: Table = Table::new("posts", ID, &[ID, TITLE, USER_ID]);

    pub const ID: Column = Column::new("posts", "id", ColumnType::BigInt);
    pub const TITLE: Column = Column::new("posts", "title", ColumnType::Text);
    pub const USER_ID: Column = Column::new("posts", "user_id", ColumnType::BigInt).nullable();
}

pub mod relations {
    use rex::schema::Relation;

    use super::{posts, users};

    pub const POST_AUTHOR: Relation = Relation::has_one("author", posts::USER_ID, users::ID);
    pub const USER_POSTS: Relation = Relation::has_many("posts", users::ID, posts::USER_ID);
}

pub mod notes {
    use rex::schema::{Column, ColumnType, Table};

    pub const TABLE: Table = Table::new("notes", ID, &[ID, TITLE, DELETED_AT]);

    pub const ID: Column = Column::new("notes", "id", ColumnType::BigInt);
    pub const TITLE: Column = Column::new("notes", "title", ColumnType::Text);
    pub const DELETED_AT: Column = Column::new("notes", "deleted_at", ColumnType::Timestamp).nullable();
}

pub fn ddl(backend: &str) -> String {
    match backend {
        "postgres" => "
            CREATE TABLE users (
                id BIGSERIAL PRIMARY KEY,
                email VARCHAR(255) NOT NULL,
                name VARCHAR(50) NOT NULL,
                age INT,
                created_at TIMESTAMPTZ,
                updated_at TIMESTAMPTZ
            );
            CREATE TABLE posts (id BIGSERIAL PRIMARY KEY, title TEXT NOT NULL, user_id BIGINT REFERENCES users (id));
            CREATE TABLE notes (id BIGSERIAL PRIMARY KEY, title TEXT NOT NULL, deleted_at TIMESTAMPTZ)"
            .into(),
        _ => "
            CREATE TABLE users (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                email VARCHAR(255) NOT NULL,
                name VARCHAR(50) NOT NULL,
                age INT,
                created_at TIMESTAMP,
                updated_at TIMESTAMP
            );
            CREATE TABLE posts (id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, user_id INTEGER REFERENCES users (id));
            CREATE TABLE notes (id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, deleted_at TIMESTAMP)"
            .into(),
    }
}
