mod aggregate;
pub use aggregate::{check_files, check_with_facts_for_aggregate};
pub use no_mistakes_playwright::nextjs_no_api_routes::{
    finding_for_file, is_nextjs_api_route, RULE_ID,
};

#[cfg(test)]
use anyhow::Result;
#[cfg(test)]
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
#[cfg(test)]
use no_mistakes_rule_kernel::finding::RuleFinding;
#[cfg(test)]
use std::path::{Path, PathBuf};

#[cfg(test)]
fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    crate::ensure_installed();
    no_mistakes_core::codebase::rules::nextjs_no_api_routes::check(root, config)
}

#[cfg(test)]
mod tests;
