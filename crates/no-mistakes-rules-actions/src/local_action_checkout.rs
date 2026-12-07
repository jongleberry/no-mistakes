//! `github-actions-local-action-checkout` workflow ordering and sparse-checkout evaluation.

use serde::Deserialize;

mod locations;
mod scan;

pub const RULE_ID: &str = "github-actions-local-action-checkout";

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {}

pub use scan::{check_source, unresolved};

#[cfg(test)]
mod tests;
