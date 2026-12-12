//! Rust client infrastructure boundary.

pub mod locator;

pub mod identity;

pub mod http;

// The CLI's file-backed retry lease uses openat/flock. Desktop sessions do not use it.
#[cfg(unix)]
pub mod retry_store;
#[cfg(windows)]
mod windows_descriptor;

pub mod session;
pub mod websocket;
