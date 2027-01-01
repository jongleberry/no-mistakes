//! Process-wide invocation locking, deadlines, watchdogs, and child process-tree control.

pub mod go_path;
pub mod hooks;
mod invocation;
pub mod keyed_diff;
pub mod platform;
pub mod repo_path;

pub use hooks::{register_diagnostics_hooks, DiagnosticsHooks, DiagnosticsObserver};
pub use invocation::*;
pub use platform::stack;
pub use repo_path::cli_target::resolve_cli_target_os_path;
pub use repo_path::{RepoPath, RepoPathError};

#[cfg(test)]
mod test_support;
