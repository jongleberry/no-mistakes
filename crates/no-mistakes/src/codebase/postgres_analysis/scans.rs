use super::options::EmbeddedSqlOptions;
use crate::codebase::rules::{
    path_filter::RulePathFilter, target_roots::RuleDiscoveryScope, RuleGlobFilter,
};
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// The same file and discovery constraints used when reporting held-client findings.
pub struct HeldClientScan {
    paths: RulePathFilter,
    discovery: RuleDiscoveryScope,
}

impl HeldClientScan {
    #[doc(hidden)]
    pub fn new(
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
        rule: &RuleDef,
    ) -> Result<Self> {
        Ok(Self {
            paths: RulePathFilter::new(root, config, rule)?,
            discovery: RuleDiscoveryScope::new(root, config, rule),
        })
    }

    #[doc(hidden)]
    pub fn includes(&self, path: &Path) -> bool {
        self.paths.is_match(path) && self.discovery.includes(path)
    }
}

/// One embedded-SQL rule application and the paths it scans.
#[derive(Clone)]
pub struct EmbeddedSqlRuleScan {
    #[doc(hidden)]
    pub rule_id: String,
    #[doc(hidden)]
    pub annotation_seed: bool,
    #[doc(hidden)]
    pub non_ts_application: Option<Arc<RuleDef>>,
    #[doc(hidden)]
    pub suppression_audit: bool,
    ratchet_application: Option<Arc<RuleDef>>,
    ratchet_discovery: Option<Arc<RuleDiscoveryScope>>,
    ratchet_scope: Option<Arc<RulePathFilter>>,
    include: Vec<String>,
    exclude: Vec<String>,
    #[doc(hidden)]
    pub paths: Arc<RuleGlobFilter>,
}

impl EmbeddedSqlRuleScan {
    #[doc(hidden)]
    pub fn new(rule_id: &str, include: &[String], exclude: &[String]) -> Result<Self> {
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

    #[doc(hidden)]
    pub fn set_ratchet_scope(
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

    #[doc(hidden)]
    pub fn is_annotation_head(&self) -> bool {
        self.rule_id == "postgres-require-query-annotation" && !self.annotation_seed
    }

    #[doc(hidden)]
    pub fn includes_ratchet_site(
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

    #[doc(hidden)]
    pub fn unrestricted(&self) -> bool {
        self.exclude.is_empty()
            && (self.include.is_empty()
                || self
                    .include
                    .iter()
                    .any(|value| matches!(value.as_str(), "**" | "**/*")))
    }

    #[doc(hidden)]
    pub fn same_application(&self, other: &Self) -> bool {
        self.rule_id == other.rule_id
            && self.ratchet_application == other.ratchet_application
            && self.annotation_seed == other.annotation_seed
            && self.non_ts_application == other.non_ts_application
            && self.include == other.include
            && self.exclude == other.exclude
    }
}

pub type EmbeddedSqlRuleScans = BTreeMap<Arc<EmbeddedSqlOptions>, Vec<EmbeddedSqlRuleScan>>;

mod native;
pub use native::NativeSqlRatchetScope;
mod raw_sql;
pub use raw_sql::RawSqlLiteralScan;

#[doc(hidden)]
pub fn ratchet_profile_scoped(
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
