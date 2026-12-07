//! App-local glue around the `taskwarrior-rs` library crate.
//!
//! Taskwarrior domain logic (taskrc config, urgency, recurrence, filters, JSON
//! import/export) lives in the `taskwarrior-rs` crate. This module re-exports
//! it so existing `crate::core::...` paths keep resolving, and keeps the parts
//! that are specific to this app: the async worker thread (`manager`) and the
//! Android TLS trust-store setup (`tls`).

pub use taskwarrior_rs::*;

pub mod manager;
pub(crate) mod tls;

pub use manager::TaskManager;
