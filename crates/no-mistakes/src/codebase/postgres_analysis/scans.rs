use super::options::EmbeddedSqlOptions;
use crate::codebase::rules::{
    path_filter::RulePathFilter, target_roots::RuleDiscoveryScope, RuleGlobFilter,
};
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// One embedded-SQL rule application and the paths it scans.
#[derive(Clone)]
pub struct EmbeddedSqlRuleScan {
    pub(crate) rule_id: String,
    pub(crate) annotation_seed: bool,
    pub(crate) non_ts_application: Option<Arc<RuleDef>>,
    pub(crate) suppression_audit: bool,
    ratchet_application: Option<Arc<RuleDef>>,
    ratchet_discovery: Option<Arc<RuleDiscoveryScope>>,
    ratchet_scope: Option<Arc<RulePathFilter>>,
    include: Vec<String>,
    exclude: Vec<String>,
    pub(crate) paths: Arc<RuleGlobFilter>,
}

impl EmbeddedSqlRuleScan {
    pub(crate) fn new(rule_id: &str, include: &[String], exclude: &[String]) -> Result<Self> {
        Ok(Self {
            rule_id: rule_id.to_string(),
            annotation_seed: false,
            non_ts_application: None,
            suppression_audit: false,
            ratchet_application: None,
            ratchet_scope: None,
            ratchet_discovery: None,
            include: include.to_vec(),
            exclude: exclude.to_vec(),
            paths: Arc::new(crate::codebase::rules::RuleGlobFilter::new(
                rule_id, include, exclude,
            )?),
        })
    }

    pub(crate) fn set_ratchet_scope(
        &mut self,
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
        rule: &RuleDef,
    ) -> Result<()> {
        self.ratchet_scope = Some(Arc::new(
            crate::codebase::rules::path_filter::RulePathFilter::new(root, config, rule)?,
        ));
        self.ratchet_discovery = Some(Arc::new(RuleDiscoveryScope::new(root, config, rule)));
        self.ratchet_application = Some(Arc::new(rule.clone()));
        Ok(())
    }

    pub(crate) fn is_annotation_head(&self) -> bool {
        self.rule_id == "postgres-require-query-annotation" && !self.annotation_seed
    }

    pub(crate) fn includes_ratchet_site(
        &self,
        profile: &EmbeddedSqlOptions,
        path: &Path,
        relative: &str,
    ) -> bool {
        (crate::codebase::dependencies::extract::is_indexable(path)
            || (self.non_ts_application.is_some()
                && crate::codebase::postgres::prepared::supports_non_ts_sql(path, profile)))
            && self
                .ratchet_scope
                .as_ref()
                .is_some_and(|scope| scope.is_match(path))
            && self
                .ratchet_discovery
                .as_ref()
                .is_some_and(|scope| scope.includes(path))
            && self.paths.includes(relative)
    }

    pub(crate) fn unrestricted(&self) -> bool {
        self.exclude.is_empty()
            && (self.include.is_empty()
                || self
                    .include
                    .iter()
                    .any(|value| matches!(value.as_str(), "**" | "**/*")))
    }

    pub(crate) fn same_application(&self, other: &Self) -> bool {
        self.rule_id == other.rule_id
            && self.ratchet_application == other.ratchet_application
            && self.annotation_seed == other.annotation_seed
            && self.non_ts_application == other.non_ts_application
            && self.include == other.include
            && self.exclude == other.exclude
    }
}

pub type EmbeddedSqlRuleScans = BTreeMap<EmbeddedSqlOptions, Vec<EmbeddedSqlRuleScan>>;

#[derive(Clone)]
pub struct NativeSqlRatchetScope {
    pub(crate) rule_id: String,
    require_sql_extension: bool,
    sql_include: Option<Arc<globset::GlobSet>>,
    filters: Option<Arc<crate::codebase::rules::RuleGlobFilter>>,
    scope: Arc<crate::codebase::rules::path_filter::RulePathFilter>,
    discovery: Arc<RuleDiscoveryScope>,
}

impl NativeSqlRatchetScope {
    pub(crate) fn new(
        rule_id: &str,
        include: &[String],
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
        rule: &RuleDef,
    ) -> Result<Self> {
        let require_sql_extension = matches!(
            rule_id,
            "postgres-lock-inventory"
                | "postgres-lock-reason"
                | "postgres-lock-written-rows-only"
                | "postgres-generated-column-predicates"
        );
        let sql_include = crate::codebase::postgres::compile_sql_include(include)?;
        let scope = crate::codebase::rules::path_filter::RulePathFilter::new(root, config, rule)?;
        Ok(Self {
            rule_id: rule_id.to_string(),
            require_sql_extension,
            sql_include: Some(Arc::new(sql_include)),
            filters: None,
            discovery: Arc::new(RuleDiscoveryScope::new(root, config, rule)),
            scope: Arc::new(scope),
        })
    }

    pub(crate) fn for_writes(
        include: &[String],
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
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

    pub(crate) fn with_filters(mut self, include: &[String], exclude: &[String]) -> Result<Self> {
        if !include.is_empty() || !exclude.is_empty() {
            self.filters = Some(Arc::new(crate::codebase::rules::RuleGlobFilter::new(
                &self.rule_id,
                include,
                exclude,
            )?));
        }
        Ok(self)
    }

    pub(crate) fn includes(&self, path: &Path, relative: &str) -> bool {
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

pub(crate) fn ratchet_profile_scoped(
    scans: &[EmbeddedSqlRuleScan],
    profile: &EmbeddedSqlOptions,
    path: &Path,
    relative: &str,
) -> Option<(bool, bool)> {
    scans
        .iter()
        .filter(|scan| scan.includes_ratchet_site(profile, path, relative))
        .map(|scan| {
            (
                !scan.is_annotation_head(),
                scan.rule_id != "postgres-require-query-annotation",
            )
        })
        .max()
}
