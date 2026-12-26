pub mod aggregate;
pub mod locations;
pub mod matrix;
pub mod matrix_expand;
pub mod options;
pub mod policy;
pub mod scan;
pub mod summary;
pub mod suppression_accounting;
pub mod workflow_yaml;

pub const RULE_ID: &str = no_mistakes_actions_engine::ids::GITHUB_ACTIONS_RUNNER_POLICY;

#[cfg(test)]
mod tests;
