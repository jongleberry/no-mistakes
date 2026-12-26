use crate::codebase::check_facts::PlaywrightSettingsKey;
use crate::codebase::playwright_facts::{
    integration::RouteOccurrence, selectors::AppSelector, text::AppTextTarget, StaticExportValues,
};
use oxc_semantic::Semantic;
use std::collections::HashMap;

/// What the request already knows or wants from the file `source_facts` reads.
pub(crate) struct SourceRequest<'r, 'a> {
    pub(crate) collect_exports: bool,
    pub(crate) semantic: Option<&'r Semantic<'a>>,
}

#[derive(Default)]
pub(crate) struct SourceFacts {
    pub(crate) next_mappings:
        Option<Box<no_mistakes_playwright::nextjs_redirect_destinations::mappings::Mappings>>,
    pub(crate) selectors: HashMap<(PlaywrightSettingsKey, bool), Vec<AppSelector>>,
    pub(crate) text_targets: HashMap<PlaywrightSettingsKey, Vec<AppTextTarget>>,
    pub(crate) integration_routes: Vec<RouteOccurrence>,
    pub(crate) static_exports: Option<StaticExportValues>,
}
