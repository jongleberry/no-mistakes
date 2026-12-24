use super::options::Options;
use super::scan::{scan_diagnostics, ScanContext};
use super::RULE_ID;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
pub(super) use no_mistakes_playwright::nextjs_redirect_destinations::{
    finish_advisories, finish_findings, missing_tracked_inventory,
};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
mod policy;
pub(super) use policy::CollectPolicy;

pub(super) fn collect(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    snapshot: Option<&crate::codebase::ts_source::VisiblePathSnapshot>,
    policy: CollectPolicy,
    resolver: &super::PreparedConfigResolver<'_>,
) -> Result<AnalysisDiagnostics> {
    let all: Result<Vec<AnalysisDiagnostics>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| -> Result<AnalysisDiagnostics> {
            let opts: Options = rule.try_rule_options()?;
            let analysis = config.effective_rule_analysis(rule)?;
            let target_roots = super::super::target_roots(root, config, rule);
            let skip = super::super::skip_dir_set(config);
            let files: Vec<PathBuf> = all_files
                .iter()
                .filter(|path| {
                    super::super::file_allowed_by_roots_and_skip(root, &skip, path, &target_roots)
                })
                .cloned()
                .collect();
            let files = super::super::path_filter::filter_rule_files(root, config, rule, &files)?;
            if opts.tracked_routes_only {
                if let Some(snapshot) = snapshot {
                    no_mistakes_playwright::nextjs_redirect_destinations::tracked::scan(
                        root,
                        &opts,
                        &files,
                        &target_roots,
                        &ScanContext {
                            sources,
                            analysis,
                            resolver,
                            defer_suppression: policy.defer_suppression,
                        },
                        &TrackedScope {
                            root,
                            config,
                            rule,
                            snapshot,
                            target_roots: &target_roots,
                            skip: &skip,
                        },
                    )
                } else if policy.require_tracked_snapshot {
                    Err(missing_tracked_inventory(root))
                } else {
                    Ok(scan_diagnostics(
                        root,
                        &opts,
                        &files,
                        &files,
                        &target_roots,
                        &ScanContext {
                            sources,
                            analysis,
                            resolver,
                            defer_suppression: policy.defer_suppression,
                        },
                    ))
                }
            } else {
                Ok(scan_diagnostics(
                    root,
                    &opts,
                    &files,
                    &files,
                    &target_roots,
                    &ScanContext {
                        sources,
                        analysis,
                        resolver,
                        defer_suppression: policy.defer_suppression,
                    },
                ))
            }
        })
        .collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    for next in all? {
        diagnostics.append(next);
    }
    Ok(diagnostics)
}

struct TrackedScope<'a> {
    root: &'a Path,
    config: &'a NoMistakesConfig,
    rule: &'a crate::config::v2::schema::RuleDef,
    snapshot: &'a crate::codebase::ts_source::VisiblePathSnapshot,
    target_roots: &'a [PathBuf],
    skip: &'a HashSet<&'a str>,
}

impl no_mistakes_playwright::nextjs_redirect_destinations::tracked::Scope for TrackedScope<'_> {
    fn inventory(&self, root: &Path) -> Option<std::sync::Arc<Vec<PathBuf>>> {
        self.snapshot
            .git_index_available_for(root)
            .then(|| self.snapshot.git_index_paths_for(root))
    }
    fn visible(&self, root: &Path) -> std::sync::Arc<Vec<PathBuf>> {
        self.snapshot.paths_for(root)
    }
    fn allowed(&self, path: &Path) -> bool {
        super::super::file_allowed_by_roots_and_skip(self.root, self.skip, path, self.target_roots)
    }
    fn filter(&self, files: &[PathBuf]) -> Result<Vec<PathBuf>> {
        super::super::path_filter::filter_rule_files(self.root, self.config, self.rule, files)
    }
}

impl no_mistakes_playwright::nextjs_redirect_destinations::AliasResolver
    for super::PreparedConfigResolver<'_>
{
    fn resolve_alias(
        &self,
        specifier: &str,
        from: &std::path::Path,
    ) -> Option<Option<std::path::PathBuf>> {
        self.resolve_alias(specifier, from)
    }
}

/// Rules that borrow [`super::PreparedConfigResolver::project_imports`].
pub(crate) fn needs_project_imports(config: &crate::config::v2::NoMistakesConfig) -> bool {
    config.rule_configured(super::RULE_ID)
        || config.rule_configured(super::super::PRODUCTION_DEPENDENCY_DECLARATIONS)
}
