pub mod options;
pub mod scan;

pub const RULE_ID: &str = "github-actions-cache-setup-policy";

pub use options::{compile, CacheKeyShape, Compiled, Options, SetupDeadline};

pub fn validate_options(options: Options) -> anyhow::Result<()> {
    options::compile(options).map(drop)
}
