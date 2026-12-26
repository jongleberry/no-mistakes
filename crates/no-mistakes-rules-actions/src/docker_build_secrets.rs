//! `docker-build-secrets` evaluation across Dockerfiles, workflow `build-args`, and shell builds.

pub mod action_step;
mod build_push;
mod composite;
pub mod dockerfile;
mod env_bindings;
mod expr_values;
pub mod findings;
mod flag_value;
mod invoked_scripts;
use no_mistakes_actions_engine::mask;
pub mod options;
mod run_defaults;
pub(crate) mod secret_expr;
mod shell_args;
pub mod shell_build;
mod shell_docker;
mod shell_invoke;
mod shell_walk;

pub const RULE_ID: &str = no_mistakes_actions_engine::ids::DOCKER_BUILD_SECRETS;

pub use action_step::{check_workflow_yaml, ActionScriptRef};
pub use dockerfile::{check_dockerfile_document, check_dockerfile_source};
pub use findings::unresolved;
pub use options::{compile_options, validate_options, CompiledOptions, Options};
pub use shell_build::check_shell_source;

#[cfg(test)]
mod tests;
