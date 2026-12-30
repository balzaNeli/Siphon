//! Siphon download engine: protocol-agnostic core, decoupled from queue and storage.

pub mod chunk;
pub mod engine;
pub mod filename;
pub mod hash;
pub mod http;
pub mod limiter;
pub mod protocol;
pub mod retry;
pub mod router;
pub mod scheduler;
pub mod state;
pub mod types;
pub mod writer;

/// Keep independent downloads running after a task panics inside a critical section.
#[track_caller]
pub fn recover_lock<T>(error: std::sync::PoisonError<T>) -> T {
    eprintln!(
        "siphon: recuperando acesso após falha em {}",
        std::panic::Location::caller()
    );
    error.into_inner()
}
