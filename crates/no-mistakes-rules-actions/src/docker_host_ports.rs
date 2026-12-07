use serde::Deserialize;

mod flags;
mod mapping;
mod ports;
mod publish;
mod runs;
mod shell;

pub const RULE_ID: &str = "github-actions-docker-host-ports";

/// The rule has no options. A non-empty options map is rejected.
#[derive(Debug, Default, Deserialize)]
pub struct Options;

pub use runs::check_parsed;

#[cfg(test)]
mod tests;
