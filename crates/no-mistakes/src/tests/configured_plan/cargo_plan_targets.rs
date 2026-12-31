use crate::codebase::rules::path_filter::GlobMatcher;
use crate::tests::configured_plan::{compile_globset, configured_environment};
use crate::tests::plan::relative_path;
use crate::tests::PlanArgs;
use crate::tests::TestFramework;
use anyhow::Result;
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use no_mistakes::config::v2::schema::NoMistakesConfig;
use no_mistakes::fx::{FxHashSet, PathSet};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub struct CargoPlanView {
    pub(super) workspace_config_fallback: bool,
    pub(super) filtered_discovered: DiscoveredTests,
    pub unfiltered_discovered: DiscoveredTests,
    pub(super) candidate_test_set: HashSet<PathBuf>,
    pub missing_features: std::collections::BTreeMap<String, String>,
    pub disabled_changes: BTreeSet<String>,
    pub(in crate::tests) doc_packages: PathSet,
    pub(in crate::tests) doctest_roots: PathSet,
    pub(super) configured_packages: PathSet,
    pub(super) allowed_fallback_entries: PathSet,
}

impl CargoPlanView {
    #[doc(hidden)]
    pub fn doctest_roots(&self) -> &PathSet {
        &self.doctest_roots
    }

    #[doc(hidden)]
    pub fn scoped_test_file_count(&self) -> usize {
        self.unfiltered_discovered
            .tests
            .iter()
            .chain(&self.doctest_roots)
            .collect::<FxHashSet<_>>()
            .len()
    }
}

pub(in crate::tests) fn build_cargo_plan_view(
    args: &PlanArgs,
    prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
    graph: &DepGraph,
    base: &DiscoveredTests,
    changed_files: &[PathBuf],
) -> Result<CargoPlanView> {
    #[cfg(any(test, feature = "test-support"))]
    prepared
        .cargo_view_builds
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = prepared.root.as_path();
    let config = &prepared.config;
    let env = configured_environment(args, TestFramework::Cargo, config)?;
    let include = compile_globset(&env.include)?;
    let exclude = compile_globset(&env.exclude)?;
    let requested = GlobMatcher::new(&args.include_glob, "includeGlob")?;
    let is_allowed = |path: &Path| {
        let rel = relative_path(root, path);
        include.as_ref().is_none_or(|set| set.is_match(&rel))
            && exclude.as_ref().is_none_or(|set| !set.is_match(&rel))
            && (requested.is_empty() || requested.is_match(&rel))
    };
    Ok(project(
        root,
        config,
        graph,
        base,
        changed_files,
        is_allowed,
        args.global_config_fallback
            .or(env.global_config_fallback)
            .unwrap_or(true),
    ))
}

pub(super) mod gates;
mod impact;
mod projection;
mod scope;
use projection::project;
