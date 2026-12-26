pub mod options;
pub mod scan;

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_CACHE_SETUP_POLICY as RULE_ID;

pub use options::{compile, CacheKeyShape, Compiled, Options, SetupDeadline};

pub fn validate_options(options: Options) -> anyhow::Result<()> {
    options::compile(options).map(drop)
}
