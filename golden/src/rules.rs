//! Validation rule sets. Rules are values; a typo in a rule name does not compile.

use efesus::prelude::*;
use efesus::rules::{between, email, integer, max, min, required};

use crate::schema::{posts, tags, users};

pub fn user() -> Rules {
    user_update().field(users::EMAIL, [required(), email(), max(255)])
}

/// Rules for the fields a user may change later (the email is fixed after sign-up).
pub fn user_update() -> Rules {
    Rules::new().field(users::NAME, [required(), min(2), max(50)]).field(users::AGE, [integer(), between(13, 130)])
}

pub fn post() -> Rules {
    Rules::new().field(posts::TITLE, [required(), min(3), max(200)]).field(posts::BODY, [required()])
}

/// Creating a post also needs its author.
pub fn new_post() -> Rules {
    post().field(posts::USER_ID, [required(), integer()])
}

pub fn tag() -> Rules {
    Rules::new().field(tags::NAME, [required(), min(2), max(50)])
}
