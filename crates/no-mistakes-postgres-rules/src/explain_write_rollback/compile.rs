use super::RULE_ID;
use anyhow::{bail, Result};
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub sql_include: Vec<String>,
}

pub fn validate_options(options: &Options) -> Result<GlobMatcher> {
    if options.sql_include.is_empty() {
        bail!("{RULE_ID} requires options.sqlInclude to select standalone SQL scripts");
    }
    GlobMatcher::new(&options.sql_include, &format!("{RULE_ID} sqlInclude"))
}
