use crate::codebase::rules::{
    path_filter::RulePathFilter, target_roots::RuleDiscoveryScope, RuleGlobFilter,
};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_postgres_rules::sql_statement_policy::{self, RawSqlExemptCall};
use std::path::Path;

/// One `postgres-sql-statement-policy` application with `reportRawSqlLiterals: true`.
pub struct RawSqlLiteralScan {
    paths: RulePathFilter,
    discovery: RuleDiscoveryScope,
    option_paths: RuleGlobFilter,
    exempt_calls: Vec<RawSqlExemptCall>,
}

impl RawSqlLiteralScan {
    pub(crate) fn for_rule(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
    ) -> Result<Option<Self>> {
        let options: sql_statement_policy::Options = rule.try_rule_options()?;
        if !options.report_raw_sql_literals {
            return Ok(None);
        }
        let (option_paths, policy) = sql_statement_policy::compile_with_scope(&options, || {
            RuleGlobFilter::new(
                sql_statement_policy::RULE_ID,
                &options.include,
                &options.exclude,
            )
        })?;
        Ok(Some(Self {
            paths: RulePathFilter::new(root, config, rule)?,
            discovery: RuleDiscoveryScope::new(root, config, rule),
            option_paths,
            exempt_calls: policy.raw_sql_exempt_calls,
        }))
    }

    pub(crate) fn includes(&self, root: &Path, path: &Path) -> bool {
        if !crate::codebase::dependencies::extract::is_indexable(path) {
            return false;
        }
        let rel = crate::codebase::ts_source::relative_slash_path(root, path);
        self.paths.is_match(path)
            && self.discovery.includes(path)
            && self.option_paths.includes(&rel)
    }

    pub(crate) fn exempt_calls(&self) -> &[RawSqlExemptCall] {
        &self.exempt_calls
    }
}
