pub const RULE_ID: &str = "github-actions-pr-diff-range";

mod checkout;
mod diff;
mod env_read;
mod exprs;
pub mod options;
mod pairs;
mod pairs_locate;
mod revisions;
pub mod runs;
mod shell_guard;
mod step_judge;
mod verdicts;
mod verdicts_helpers;
mod yaml_shapes;
