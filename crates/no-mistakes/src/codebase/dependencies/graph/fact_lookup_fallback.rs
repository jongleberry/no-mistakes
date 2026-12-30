use super::{RouteReachableFiles, TsFactLookup};
use crate::codebase::analysis_session::parsing::unread::failure;
use crate::codebase::ts_source::facts::{TsFactMap, TsFactPlan, TsFileFacts};
use anyhow::Result;
use no_mistakes_ts_facts::unread::Unread;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod universe;
pub(crate) use universe::same_graph_universe;

include!("fact_lookup_fallback/header.rs");

impl TsFactLookup for FallbackTsFactLookup<'_> {
    fn companion_import_plans(
        &self,
    ) -> &[Arc<crate::codebase::check_facts::PreparedCompanionImportPlan>] {
        if self.reuse_primary_playwright_cache {
            self.primary.companion_import_plans()
        } else {
            &[]
        }
    }
    fn playwright_imports(&self) -> Option<crate::codebase::import_lookup::PreparedImportParts> {
        self.reuse_primary_playwright_cache
            .then(|| self.primary.playwright_imports())
            .flatten()
    }
    fn get_production_imports(&self, path: &Path) -> Option<&[super::ExtractedImport]> {
        let fallback = || super::fact_lookup_production::from_ts(self.fallback.get(path)?, path);
        let primary = || self.primary.get_production_imports(path);
        if self.prefer_fallback {
            fallback().or_else(primary)
        } else {
            primary().or_else(fallback)
        }
    }
    fn integration_route_links(
        &self,
        source: &crate::config::v2::schema::RouteCoverageSource,
    ) -> Option<&Result<Vec<crate::codebase::playwright_facts::integration::RouteLink>, String>>
    {
        self.primary
            .integration_route_links(source)
            .or_else(|| self.fallback.integration_route_links(source))
    }
    fn get_ts_facts(&self, path: &Path) -> Option<&TsFileFacts> {
        if self.prefer_fallback {
            match self.fallback.get(path) {
                Some(facts) => Some(facts),
                None => self.primary.get_ts_facts(path),
            }
        } else {
            match self.primary.get_ts_facts(path) {
                Some(facts) => Some(facts),
                None => self.fallback.get(path),
            }
        }
    }

    fn covers_ts_fact_plan(&self, _required: TsFactPlan) -> bool {
        true
    }

    fn graph_files(&self) -> Option<&[PathBuf]> {
        Some(self.graph_files)
    }
    fn get_playwright_facts(
        &self,
        path: &Path,
    ) -> Option<&crate::codebase::check_facts::PlaywrightTestFacts> {
        self.primary.get_playwright_facts(path)
    }
    fn get_playwright_parse_error(&self, path: &Path) -> Option<&str> {
        if self.prefer_fallback {
            match self
                .fallback
                .get(path)
                .and_then(|facts| facts.parse_error.as_deref())
            {
                Some(error) => Some(error),
                None => self.primary.get_playwright_parse_error(path),
            }
        } else {
            match self.primary.get_playwright_parse_error(path) {
                Some(error) => Some(error),
                None => self
                    .fallback
                    .get(path)
                    .and_then(|facts| facts.parse_error.as_deref()),
            }
        }
    }
    fn playwright_source_files(&self) -> Option<&[PathBuf]> {
        if self.reuse_primary_playwright_cache {
            self.primary.playwright_source_files()
        } else {
            None
        }
    }
    fn playwright_matcher_warnings(&self, project: Option<&str>) -> &[String] {
        if self.reuse_primary_playwright_cache {
            self.primary.playwright_matcher_warnings(project)
        } else {
            &[]
        }
    }
    fn get_playwright_test_selection(
        &self,
        settings: &crate::codebase::playwright_facts::Settings,
    ) -> Option<&crate::codebase::check_facts::PreparedPlaywrightTests> {
        self.reuse_primary_playwright_cache
            .then(|| self.primary.get_playwright_test_selection(settings))
            .flatten()
    }
    fn get_playwright_test_files(
        &self,
        project: Option<&str>,
    ) -> Option<Arc<Vec<crate::codebase::playwright_facts::DiscoveredTestFile>>> {
        if self.reuse_primary_playwright_cache {
            self.primary.get_playwright_test_files(project)
        } else {
            None
        }
    }
    fn get_playwright_fetch_facts(
        &self,
        path: &Path,
    ) -> Option<Result<crate::fetch::file_facts::ParsedFileFacts, Unread>> {
        if !self.reuse_primary_playwright_cache {
            return None;
        }
        let fallback = playwright_fetch_parse_error(self.fallback, path);
        let primary = self.primary.get_playwright_fetch_facts(path);
        if self.prefer_fallback {
            fallback.or(primary)
        } else {
            primary.or(fallback)
        }
    }

    fn get_or_compute_app_selector_occurrences(
        &self,
        settings: &crate::codebase::playwright_facts::Settings,
        scan_html_ids: bool,
        compute: &dyn Fn()
            -> Result<Vec<crate::codebase::playwright_facts::selectors::AppSelector>>,
    ) -> Result<Arc<Vec<crate::codebase::playwright_facts::selectors::AppSelector>>> {
        self.playwright_scan_lookup()
            .get_or_compute_app_selector_occurrences(settings, scan_html_ids, compute)
    }

    fn playwright_route_scan(
        &self,
        settings: &crate::codebase::playwright_facts::Settings,
    ) -> Option<Arc<crate::codebase::playwright_facts::PlaywrightRouteScan>> {
        self.playwright_scan_lookup()
            .playwright_route_scan(settings)
    }

    fn get_or_compute_app_text_targets(
        &self,
        settings: &crate::codebase::playwright_facts::Settings,
        compute: &dyn Fn() -> Result<Vec<crate::codebase::playwright_facts::text::AppTextTarget>>,
    ) -> Result<Arc<Vec<crate::codebase::playwright_facts::text::AppTextTarget>>> {
        self.playwright_scan_lookup()
            .get_or_compute_app_text_targets(settings, compute)
    }

    fn get_or_compute_route_reachable_files(
        &self,
        settings: &crate::codebase::playwright_facts::Settings,
        compute: &dyn Fn() -> Result<RouteReachableFiles>,
    ) -> Result<Arc<RouteReachableFiles>> {
        self.playwright_scan_lookup()
            .get_or_compute_route_reachable_files(settings, compute)
    }
}
