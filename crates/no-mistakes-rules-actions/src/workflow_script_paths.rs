pub const RULE_ID: &str = "github-actions-workflow-script-paths";

pub mod emit;
mod extract;
pub mod options;
pub mod reusable;
pub mod scripts;
mod shell_cmd;
pub mod triggers;
pub mod working_dir;
