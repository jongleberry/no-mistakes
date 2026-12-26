//! `github-actions-local-action-checkout` workflow ordering and sparse-checkout evaluation.

use serde::Deserialize;

mod locations;
mod scan;

pub const RULE_ID: &str = no_mistakes_actions_engine::ids::GITHUB_ACTIONS_LOCAL_ACTION_CHECKOUT;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {}

pub use scan::{check_source, unresolved};

#[cfg(test)]
mod tests;
