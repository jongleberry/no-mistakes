//! `docker-build-secrets` evaluation across Dockerfiles, workflow `build-args`, and shell builds.

pub mod action_step;
mod build_push;
pub mod dockerfile;
pub mod findings;
mod invoked_scripts;
pub mod options;
pub(crate) mod secret_expr;
mod shell_args;
pub mod shell_build;
mod shell_docker;
mod shell_invoke;
mod shell_walk;

pub const RULE_ID: &str = "docker-build-secrets";

pub use action_step::{check_workflow_yaml, ActionScriptRef};
pub use dockerfile::{check_dockerfile_source, check_dockerfile_tree};
pub use findings::unresolved;
pub use options::{compile_options, validate_options, CompiledOptions, Options};
pub use shell_build::check_shell_source;

#[cfg(test)]
mod shell_tests;
#[cfg(test)]
mod tests;
