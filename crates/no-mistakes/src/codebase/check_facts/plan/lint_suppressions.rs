use super::CheckFactPlan;
use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::ts_source::facts::TsFileFacts;
use std::path::Path;
use std::sync::Arc;

impl CheckFactPlan {
    pub(crate) fn has_lint_suppression_path(&self, path: &Path) -> bool {
        !self.lint_suppression_paths.is_empty()
            && (self.lint_suppression_paths.contains(path)
                || self
                    .lint_suppression_paths
                    .contains(&crate::codebase::ts_resolver::normalize_path(path)))
    }

    pub(crate) fn collect_lint_suppressions(
        &self,
        path: &Path,
        program: &oxc_ast::ast::Program<'_>,
        source: &str,
    ) -> Option<Box<dyn std::any::Any + Send + Sync>> {
        self.has_lint_suppression_path(path).then(|| {
            crate::codebase::rule_analysis_hooks::collect_lint_suppressions(program, source)
        })
    }

    pub(crate) fn has_native_boundary_path(&self, path: &Path) -> bool {
        self.server_route_client_boundary
            && !self.native_boundary_paths.is_empty()
            && (self.native_boundary_paths.contains(path)
                || self
                    .native_boundary_paths
                    .contains(&crate::codebase::ts_resolver::normalize_path(path)))
    }

    pub(crate) fn collect_non_ts_lint_suppression_facts(
        &self,
        session: &crate::codebase::analysis_session::AnalysisSession,
        path: &Path,
        source: Arc<str>,
    ) -> CheckFileFacts {
        let stored_source =
            super::super::file::should_store_source(self, path).then(|| Arc::clone(&source));
        let (lint_suppressions, lint_error) = if self.has_lint_suppression_path(path) {
            let (payload, err) =
                crate::codebase::rules::forbidden_lint_suppressions::collect_non_ts_opaque(
                    session,
                    path,
                    &source,
                    self.csharp_attribute_paths.contains(path),
                );
            (Some(payload), err)
        } else {
            (None, None)
        };
        let (server_route_client_boundary, boundary_error) = if self.has_native_boundary_path(path)
        {
            let (facts, err) =
                crate::codebase::rules::server_route_client_boundary::native::extract_native(
                    path, &source,
                );
            (Some(facts), err)
        } else {
            (
                self.server_route_client_boundary.then(Default::default),
                None,
            )
        };
        let ts_source = (self.graph.source || stored_source.is_some()).then_some(source);
        CheckFileFacts {
            ts: Arc::new(TsFileFacts {
                parse_error: lint_error.clone(),
                source: ts_source,
                ..TsFileFacts::default()
            }),
            source: stored_source,
            lint_suppressions,
            parse_error: lint_error,
            parsed: true,
            server_route_client_boundary,
            server_route_client_boundary_error: boundary_error,
            ..CheckFileFacts::default()
        }
    }
}
