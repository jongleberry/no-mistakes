use super::matching::SiteTargetClassification;
use super::options::Target;
use crate::call_graph::CallSiteView;
use no_mistakes_ts_facts::extract::ImportedBinding;
use no_mistakes_ts_facts::module_facts::TypeScriptModuleFacts;
use std::path::Path;

/// Borrowed TypeScript module and parse facts for `queue-rate-limit-error-delay`.
#[derive(Clone, Copy, Default)]
pub struct RateLimitFileFacts<'a> {
    pub parse_error: Option<&'a str>,
    pub operational_error: Option<&'a str>,
    pub fatal_parse_error: bool,
    pub imported_bindings: &'a [ImportedBinding],
    pub module_bindings: Option<&'a TypeScriptModuleFacts>,
}

/// Host adapter supplying call sites, file facts, and target classification.
pub trait RateLimitDelayHost: Sync {
    type Site: CallSiteView;

    fn resolved_call_sites(&self) -> &[Self::Site];
    fn file_facts(&self, file: &Path) -> Option<RateLimitFileFacts<'_>>;
    fn classify_site_targets<'a>(
        &self,
        targets: &'a [Target],
        site: &Self::Site,
    ) -> SiteTargetClassification<'a>;
}
