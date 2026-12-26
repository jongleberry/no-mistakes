use super::PlaywrightSettingsKey;
use crate::codebase::playwright_facts::{selectors::AppSelector, text::AppTextTarget};
use dashmap::DashMap;
use std::sync::Arc;

pub(super) type AppSelectorOccurrencesCache =
    Arc<DashMap<(PlaywrightSettingsKey, bool), Result<Arc<Vec<AppSelector>>, String>>>;
pub(super) type PlaywrightRoutesCache = Arc<
    DashMap<PlaywrightSettingsKey, Arc<crate::codebase::playwright_facts::PlaywrightRouteScan>>,
>;
pub(super) type AppTextTargetsCache =
    Arc<DashMap<PlaywrightSettingsKey, Result<Arc<Vec<AppTextTarget>>, String>>>;
pub(super) type RouteReachableFilesCache = Arc<
    DashMap<
        PlaywrightSettingsKey,
        Result<Arc<crate::codebase::dependencies::graph::RouteReachableFiles>, String>,
    >,
>;
