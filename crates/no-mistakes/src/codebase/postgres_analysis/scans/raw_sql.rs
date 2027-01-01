use crate::codebase::rules::{
    path_filter::RulePathFilter, target_roots::RuleDiscoveryScope, RuleGlobFilter,
};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_postgres_engine::sql_statement_policy::{
    compile_exempt_calls, RawSqlExemptCall, RULE_ID,
};
use serde::Deserialize;
use std::path::Path;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RawSqlLiteralOptions {
    include: Vec<String>,
    exclude: Vec<String>,
    report_raw_sql_literals: bool,
    raw_sql_exempt_calls: Vec<RawSqlExemptCall>,
}

/// One `postgres-sql-statement-policy` application with `reportRawSqlLiterals: true`.
pub struct RawSqlLiteralScan {
    paths: RulePathFilter,
    discovery: RuleDiscoveryScope,
    option_paths: RuleGlobFilter,
    exempt_calls: Vec<RawSqlExemptCall>,
}

impl RawSqlLiteralScan {
    #[doc(hidden)]
    pub fn for_rule(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
    ) -> Result<Option<Self>> {
        let options: RawSqlLiteralOptions = rule.try_rule_options()?;
        if !options.report_raw_sql_literals {
            return Ok(None);
        }
        let exempt_calls = compile_exempt_calls(&options.raw_sql_exempt_calls)?;
        let option_paths = RuleGlobFilter::new(RULE_ID, &options.include, &options.exclude)?;
        Ok(Some(Self {
            paths: RulePathFilter::new(root, config, rule)?,
            discovery: RuleDiscoveryScope::new(root, config, rule),
            option_paths,
            exempt_calls,
        }))
    }

    #[doc(hidden)]
    pub fn includes(&self, root: &Path, path: &Path) -> bool {
        if !crate::codebase::dependencies::extract::is_indexable(path) {
            return false;
        }
        let rel = crate::codebase::ts_source::relative_slash_path(root, path);
        self.paths.is_match(path)
            && self.discovery.includes(path)
            && self.option_paths.includes(&rel)
    }

    #[doc(hidden)]
    pub fn exempt_calls(&self) -> &[RawSqlExemptCall] {
        &self.exempt_calls
    }
}
