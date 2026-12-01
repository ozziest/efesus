//! Reusable forms (fillable + rules). One value, used by several endpoints.

use rex::prelude::*;

use crate::rules;
use crate::schema::{posts, users};

pub fn new_user() -> Form {
    Form::new().fillable([users::EMAIL, users::NAME, users::AGE]).validate(rules::user())
}

pub fn user_update() -> Form {
    Form::new().fillable([users::NAME, users::AGE]).validate(rules::user_update())
}

pub fn new_post() -> Form {
    Form::new().fillable([posts::USER_ID, posts::TITLE, posts::BODY, posts::PUBLISHED]).validate(rules::new_post())
}

pub fn post_update() -> Form {
    Form::new().fillable([posts::TITLE, posts::BODY, posts::PUBLISHED]).validate(rules::post())
}
