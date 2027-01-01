use crate::codebase::rules::{
    path_filter::RulePathFilter, target_roots::RuleDiscoveryScope, RuleGlobFilter,
};
use crate::config::v2::{schema::RuleDef, Effort, NoMistakesConfig};
use anyhow::Result;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone)]
pub struct NativeSqlRatchetScope {
    #[doc(hidden)]
    pub rule_id: String,
    require_sql_extension: bool,
    sql_include: Option<Arc<globset::GlobSet>>,
    filters: Option<Arc<RuleGlobFilter>>,
    scope: Arc<RulePathFilter>,
    discovery: Arc<RuleDiscoveryScope>,
}

impl NativeSqlRatchetScope {
    #[doc(hidden)]
    pub fn new(
        rule_id: &str,
        include: &[String],
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
    ) -> Result<Self> {
        let require_sql_extension = requires_sql_extension(rule_id, config, rule)?;
        let sql_include = crate::codebase::postgres::compile_sql_include(include)?;
        let scope = RulePathFilter::new(root, config, rule)?;
        Ok(Self {
            rule_id: rule_id.to_string(),
            require_sql_extension,
            sql_include: Some(Arc::new(sql_include)),
            filters: None,
            discovery: Arc::new(RuleDiscoveryScope::new(root, config, rule)),
            scope: Arc::new(scope),
        })
    }

    #[doc(hidden)]
    pub fn for_writes(
        include: &[String],
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
    ) -> Result<Self> {
        let rule_id = &rule.rule;
        let filters = RuleGlobFilter::new(rule_id, include, &[])?;
        let scope = RulePathFilter::new(root, config, rule)?;
        Ok(Self {
            rule_id: rule_id.clone(),
            require_sql_extension: true,
            sql_include: None,
            filters: Some(Arc::new(filters)),
            discovery: Arc::new(RuleDiscoveryScope::new(root, config, rule)),
            scope: Arc::new(scope),
        })
    }

    #[doc(hidden)]
    pub fn with_filters(mut self, include: &[String], exclude: &[String]) -> Result<Self> {
        if !include.is_empty() || !exclude.is_empty() {
            self.filters = Some(Arc::new(RuleGlobFilter::new(
                &self.rule_id,
                include,
                exclude,
            )?));
        }
        Ok(self)
    }

    #[doc(hidden)]
    pub fn includes(&self, path: &Path, relative: &str) -> bool {
        (!self.require_sql_extension || path.extension().is_some_and(|ext| ext == "sql"))
            && self.sql_include.as_ref().is_none_or(|globs| {
                crate::codebase::postgres::matches_sql_include_relative(path, relative, globs)
            })
            && self
                .filters
                .as_ref()
                .is_none_or(|filters| filters.includes(relative))
            && self.scope.is_match(path)
            && self.discovery.includes(path)
    }
}

fn requires_sql_extension(
    rule_id: &str,
    config: &NoMistakesConfig,
    rule: &RuleDef,
) -> Result<bool> {
    Ok(matches!(
        rule_id,
        "postgres-lock-inventory"
            | "postgres-lock-reason"
            | "postgres-lock-written-rows-only"
            | "postgres-generated-column-predicates"
            | "postgres-no-offset"
            | "postgres-no-duplicate-keyed-lookups"
            | "postgres-grouping-not-aggregation"
            | "postgres-json-relation-ids"
    ) || (rule_id == "postgres-no-transformed-uuid-predicates"
        && config.effective_rule_analysis(rule)?.effort == Effort::Low))
}
