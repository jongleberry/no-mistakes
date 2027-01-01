use super::options::Options;
use super::scan::{scan_diagnostics, ScanContext};
use super::RULE_ID;
use anyhow::Result;
use no_mistakes_core::codebase::rules::nextjs_redirect_destinations::PreparedConfigResolver;
use no_mistakes_core::codebase::rules::path_filter::filter_rule_files;
use no_mistakes_core::codebase::rules::{
    file_allowed_by_roots_and_skip, skip_dir_set, target_roots,
};
use no_mistakes_core::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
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
    sources: &SourceStore,
    snapshot: Option<&VisiblePathSnapshot>,
    policy: CollectPolicy,
    resolver: &PreparedConfigResolver<'_>,
) -> Result<AnalysisDiagnostics> {
    let alias_resolver = CoreAliasResolver(resolver);
    let all: Result<Vec<AnalysisDiagnostics>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| -> Result<AnalysisDiagnostics> {
            let opts: Options = rule.try_rule_options()?;
            let analysis = config.effective_rule_analysis(rule)?;
            let target_roots = target_roots(root, config, rule);
            let skip = skip_dir_set(config);
            let files: Vec<PathBuf> = all_files
                .iter()
                .filter(|path| file_allowed_by_roots_and_skip(root, &skip, path, &target_roots))
                .cloned()
                .collect();
            let files = filter_rule_files(root, config, rule, &files)?;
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
                            resolver: &alias_resolver,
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
                            resolver: &alias_resolver,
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
                        resolver: &alias_resolver,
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
    rule: &'a RuleDef,
    snapshot: &'a VisiblePathSnapshot,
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
        file_allowed_by_roots_and_skip(self.root, self.skip, path, self.target_roots)
    }
    fn filter(&self, files: &[PathBuf]) -> Result<Vec<PathBuf>> {
        filter_rule_files(self.root, self.config, self.rule, files)
    }
}

struct CoreAliasResolver<'a>(&'a PreparedConfigResolver<'a>);

impl no_mistakes_playwright::nextjs_redirect_destinations::AliasResolver for CoreAliasResolver<'_> {
    fn resolve_alias(&self, specifier: &str, from: &Path) -> Option<Option<PathBuf>> {
        self.0.resolve_alias(specifier, from)
    }
}
