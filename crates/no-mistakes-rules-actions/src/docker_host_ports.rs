use serde::Deserialize;

pub(crate) mod flags;
mod mapping;
mod ports;
mod publish;
mod runs;
mod shell;
mod workspace;

pub const RULE_ID: &str = no_mistakes_actions_engine::ids::GITHUB_ACTIONS_DOCKER_HOST_PORTS;

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Options {
    pub require_workspace_user: bool,
}

pub use runs::{check_parsed, check_parsed_with_workspace};

#[cfg(test)]
mod basic_tests;
#[cfg(test)]
mod fixture_tests;
#[cfg(test)]
mod parser_tests;
#[cfg(test)]
mod shell_command_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod workspace_mount_tests;
