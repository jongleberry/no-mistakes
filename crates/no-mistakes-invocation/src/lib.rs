//! Process-wide invocation locking, deadlines, watchdogs, and child process-tree control.

pub mod hooks;
mod invocation;
pub mod platform;
pub mod repo_path;

pub use hooks::{register_diagnostics_hooks, DiagnosticsHooks, DiagnosticsObserver};
pub use invocation::*;
pub use repo_path::{RepoPath, RepoPathError};

#[cfg(test)]
mod test_support;
