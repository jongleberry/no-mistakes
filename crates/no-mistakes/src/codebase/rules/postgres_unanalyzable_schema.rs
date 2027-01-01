use crate::codebase::check_facts::CheckFactMap;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub use no_mistakes_rule_kernel::postgres_unanalyzable_schema::uses_ddl_projection;
pub use no_mistakes_rule_kernel::postgres_unanalyzable_schema::{
    parse_gap, PARSE_DIRECTIVE, RULE_IDS,
};

pub fn diagnostics(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: &CheckFactMap,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::postgres().unanalyzable_schema_diagnostics)(root, config, files, facts)
}
