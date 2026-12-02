//! Reusable forms (fillable + rules). One value, used by several endpoints.

use efesus::prelude::*;

use crate::rules;
use crate::schema::{posts, tags, users};

pub fn new_user() -> Form {
    Form::new().fillable([users::EMAIL, users::NAME, users::AGE]).validate(rules::user())
}

pub fn user_update() -> Form {
    Form::new().fillable([users::NAME, users::AGE]).validate(rules::user_update())
}

pub fn new_post() -> Form {
    Form::new().fillable([posts::USER_ID, posts::TITLE, posts::BODY, posts::PUBLISHED]).validate(rules::new_post())
}

/// A post created under `/users/{user_id}/posts`: the URL sets `user_id`, so it is not fillable.
pub fn user_post() -> Form {
    Form::new().fillable([posts::TITLE, posts::BODY, posts::PUBLISHED]).validate(rules::post())
}

pub fn post_update() -> Form {
    Form::new().fillable([posts::TITLE, posts::BODY, posts::PUBLISHED]).validate(rules::post())
}

pub fn tag() -> Form {
    Form::new().fillable([tags::NAME]).validate(rules::tag())
}
