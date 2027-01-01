use crate::configured_plan::lockfile_seeds::{
    dotnet_dependency_seed_candidates, swift_manifest_seed_candidates,
    swift_resolved_seed_candidates,
};
use crate::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::tests::{warning_key, SelectedTest, TestFramework, Warning, WarningKey};
use std::collections::HashSet;
use std::path::Path;

pub struct NativeSemanticSeedResult {
    pub candidates: Vec<SelectedTest>,
    untraceable: Vec<NativeSemanticArtifact>,
    unread_pages: Vec<Warning>,
}

struct NativeSemanticArtifact {
    file: String,
    warning_type: &'static str,
}

impl NativeSemanticSeedResult {
    pub(crate) fn warnings(&self) -> impl Iterator<Item = Warning> + '_ {
        let untraceable = self.untraceable.iter().map(|artifact| Warning {
            r#type: artifact.warning_type.to_string(),
            message: format!(
                "`{}` changed a dependency without a causal path to a configured test; full-suite selection requires global fallback opt-in",
                artifact.file
            ),
            file: artifact.file.clone(),
            line: None,
        });
        untraceable.chain(self.unread_pages.iter().cloned())
    }

    pub fn first_untraceable(&self) -> Option<&str> {
        self.untraceable
            .first()
            .map(|artifact| artifact.file.as_str())
    }

    pub fn extend_warnings(&self, warnings: &mut Vec<Warning>, seen: &mut HashSet<WarningKey>) {
        for warning in self.warnings() {
            if seen.insert(warning_key(&warning)) {
                warnings.push(warning);
            }
        }
    }
}

pub fn native_semantic_seed_candidates(
    root: &Path,
    prepared: &PreparedTestPlanRequest,
    graph: &DepGraph,
    all_test_set: &HashSet<std::path::PathBuf>,
    framework: Option<TestFramework>,
) -> NativeSemanticSeedResult {
    let mut candidates = Vec::new();
    if matches!(framework, None | Some(TestFramework::Go)) {
        candidates.extend(go_testdata(root, prepared, all_test_set));
    }
    let mut untraceable = Vec::new();
    for seed in prepared
        .swift_resolved_analysis
        .seeds
        .iter()
        .filter(|_| matches!(framework, None | Some(TestFramework::Swift)))
    {
        let seeded =
            swift_resolved_seed_candidates(root, std::slice::from_ref(seed), graph, all_test_set);
        record_seed(
            &mut candidates,
            &mut untraceable,
            seeded,
            &seed.0,
            "swift-dependency-untraceable",
            root,
        );
    }
    for manifest in prepared
        .swift_manifest_analysis
        .seeds
        .iter()
        .filter(|_| matches!(framework, None | Some(TestFramework::Swift)))
    {
        let seeded = swift_manifest_seed_candidates(
            root,
            std::slice::from_ref(manifest),
            graph,
            all_test_set,
        );
        record_seed(
            &mut candidates,
            &mut untraceable,
            seeded,
            manifest,
            "swift-dependency-untraceable",
            root,
        );
    }
    for manifest in prepared
        .swift_manifest_analysis
        .baseline_missing_seeds
        .iter()
        .filter(|manifest| {
            matches!(framework, None | Some(TestFramework::Swift))
                && !prepared.collected.deleted.contains(manifest)
        })
    {
        // A missing-baseline manifest edit already warns and marks the plan
        // incomplete, so seed its package closure without emitting a second
        // untraceable warning when that package defines no tests. Deleted
        // manifests fall through to native deleted-manifest fallback.
        candidates.extend(swift_manifest_seed_candidates(
            root,
            std::slice::from_ref(manifest),
            graph,
            all_test_set,
        ));
    }
    for artifact in prepared
        .dotnet_dependency_analysis
        .artifacts
        .iter()
        .filter(|_| matches!(framework, None | Some(TestFramework::Dotnet)))
    {
        let seeded = dotnet_dependency_seed_candidates(
            root,
            std::slice::from_ref(artifact),
            prepared.dotnet_facts(),
            prepared.root_visible_paths(),
            graph,
            all_test_set,
        );
        record_seed(
            &mut candidates,
            &mut untraceable,
            seeded,
            &artifact.path,
            "dotnet-dependency-untraceable",
            root,
        );
    }
    let (unread_page_tests, unread_pages) =
        crate::unread_markdown::unread_page_tests(root, &prepared.unread_markdown(graph), |page| {
            crate::configured_plan_candidates::bfs_path_find_set(graph, page, all_test_set)
        });
    candidates.extend(unread_page_tests);
    NativeSemanticSeedResult {
        candidates,
        untraceable,
        unread_pages,
    }
}

fn record_seed(
    candidates: &mut Vec<SelectedTest>,
    untraceable: &mut Vec<NativeSemanticArtifact>,
    seeded: Vec<SelectedTest>,
    path: &Path,
    warning_type: &'static str,
    root: &Path,
) {
    if seeded.is_empty() {
        untraceable.push(NativeSemanticArtifact {
            file: no_mistakes_core::tests::plan::relative_path(root, path),
            warning_type,
        });
    }
    candidates.extend(seeded);
}

include!("go_testdata.rs");
