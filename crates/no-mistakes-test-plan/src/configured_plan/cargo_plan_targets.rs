use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::rules::path_filter::GlobMatcher;
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use no_mistakes_core::fx::{FxHashSet, PathSet};
use no_mistakes_core::tests::plan::relative_path;
use no_mistakes_core::tests::plan_config::{compile_globset, configured_environment};
use no_mistakes_core::tests::PlanArgs;
use no_mistakes_core::tests::TestFramework;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub struct CargoPlanView {
    pub workspace_config_fallback: bool,
    pub filtered_discovered: DiscoveredTests,
    pub unfiltered_discovered: DiscoveredTests,
    pub candidate_test_set: HashSet<PathBuf>,
    pub missing_features: std::collections::BTreeMap<String, String>,
    pub disabled_changes: BTreeSet<String>,
    pub doc_packages: PathSet,
    doctest_roots: PathSet,
    pub configured_packages: PathSet,
    pub allowed_fallback_entries: PathSet,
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

pub fn build_cargo_plan_view(
    args: &PlanArgs,
    prepared: &crate::prepared_plan::PreparedTestPlanRequest,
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

pub mod gates;
mod impact;
mod projection;
mod scope;
use projection::project;
