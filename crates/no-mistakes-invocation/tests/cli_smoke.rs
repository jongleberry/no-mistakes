//! Run CLI integration checks through the already-built executable.
// Workspace validation runs the shared tests in the core suite with Cargo's exact CLI path.
#![cfg(all(any(windows, target_os = "macos"), not(nm_workspace_validation)))]

#[path = "cli_invocation.rs"]
mod cli_invocation;

#[cfg(unix)]
#[path = "../../no-mistakes-cli/tests/common/saved_fixture.rs"]
mod saved_fixture;
