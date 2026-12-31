//! Warnings and deleted-file selection for Angular `fileReplacements`.

use super::angular::angular_runs;
use super::{
    impact_reason_label, path_confidence, relative_path, slash_node_name, DepGraph, HashMap,
    ImpactReason, NodeId, Path, PathBuf, SelectedTest, Warning,
};
use crate::codebase::angular_workspace::{BuildChoice, UnreadableKind};

/// Warn about a manifest that cannot be read, or a test build that cannot be
/// resolved, when the changed file could be affected by either. Selection
/// stays as it would be without them: no replacement edge is guessed.
pub fn angular_warnings(graph: &DepGraph, root: &Path, changed: &Path) -> Vec<Warning> {
    let data = graph.angular();
    let workspace = data.workspace();
    let mut warnings = Vec::new();
    for manifest in &workspace.unreadable {
        if manifest
            .manifest
            .parent()
            .is_some_and(|dir| changed.starts_with(dir))
        {
            let file = crate::codebase::ts_source::relative_slash_path(root, &manifest.manifest);
            let what = match manifest.kind {
                UnreadableKind::Read => "read",
                UnreadableKind::Parse => "parsed",
            };
            warnings.push(Warning {
                r#type: "angular-config-unreadable".to_string(),
                message: format!(
                    "`{file}` could not be {what} ({}). Angular `fileReplacements` cannot be followed there, so tests keep the ordinary selection.",
                    manifest.message
                ),
                file,
                line: None,
            });
        }
    }
    for run in workspace.unit_test_runs(data.configuration()) {
        let BuildChoice::Possible {
            project,
            target,
            reason,
        } = &run.build
        else {
            continue;
        };
        let touches = data.sets().iter().any(|set| {
            &set.variant.project == project
                && &set.variant.target == target
                && set.entries.iter().any(|entry| entry.with == changed)
        });
        if touches {
            let file = crate::codebase::ts_source::relative_slash_path(root, changed);
            warnings.push(Warning {
                r#type: "angular-build-unresolved".to_string(),
                message: format!(
                    "Angular unit-test target `{}:{}` has no resolvable build ({reason}); every `fileReplacements` array of `{project}:{target}` stays possible.",
                    run.project, run.target
                ),
                file,
                line: None,
            });
        }
    }
    warnings
}

/// A deleted replacement file still breaks every build that names it. Select
/// the tests of each unit-test run that builds with it, through the importers
/// of the file it replaced, with the deleted file as the first step.
pub fn deleted_replacement_tests(
    graph: &DepGraph,
    root: &Path,
    deleted: &Path,
    is_test: impl Fn(&Path) -> bool + Copy,
    selected: &mut HashMap<PathBuf, SelectedTest>,
) {
    let start = NodeId::file(deleted);
    let rel_deleted = relative_path(root, deleted);
    for run in angular_runs(graph, &start, &HashMap::new(), is_test) {
        for (test, edge_path) in &run.hits {
            let Some(path) = test.as_file() else { continue };
            let mut chain = vec![slash_node_name(test, root)];
            let mut current = test;
            while let Some((parent, _)) = run.parents.get(current) {
                chain.push(slash_node_name(parent, root));
                current = parent;
            }
            chain.reverse();
            let via = edge_path
                .iter()
                .map(|kind| impact_reason_label(*kind).to_string())
                .collect();
            let reason = ImpactReason::new(rel_deleted.clone(), chain, via, Vec::new());
            let entry = selected
                .entry(path.to_path_buf())
                .or_insert_with(|| SelectedTest {
                    kind: None,
                    native_scope: Default::default(),
                    test_file: relative_path(root, path),
                    confidence: path_confidence(edge_path),
                    targets: Vec::new(),
                    reasons: Vec::new(),
                });
            entry.reasons.push(reason);
        }
    }
}
