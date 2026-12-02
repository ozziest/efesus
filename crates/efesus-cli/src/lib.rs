//! Library part of the `efesus` CLI (the binary is a thin wrapper; tests use this directly).
#![forbid(unsafe_code)]

pub mod codegen;
pub mod commands;
pub mod config;
pub mod introspect;
pub mod new;
pub mod relations;
