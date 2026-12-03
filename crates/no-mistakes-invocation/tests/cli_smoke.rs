//! Run CLI integration checks through the already-built executable.
// Workspace validation runs the shared tests in the core suite with Cargo's exact CLI path.
#![cfg(all(any(windows, target_os = "macos"), not(nm_workspace_validation)))]

#[cfg_attr(windows, allow(unused_imports, reason = "Unix uses the pipe helpers."))]
mod cli_invocation;

#[cfg(unix)]
#[path = "../../no-mistakes/tests/common/saved_fixture.rs"]
mod saved_fixture;
