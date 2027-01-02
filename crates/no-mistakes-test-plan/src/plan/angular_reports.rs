//! Warnings and deleted-file selection for Angular `fileReplacements`.

use super::angular_runs;
use crate::plan::{
    impact_reason_label, path_confidence, relative_path, slash_node_name, DepGraph, HashMap,
    ImpactReason, NodeId, Path, PathBuf, SelectedTest, Warning,
};
use no_mistakes_core::codebase::angular_workspace::{BuildChoice, UnreadableKind};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::relative_slash_path;

pub fn push_angular_warnings(
    graph: &DepGraph,
    root: &Path,
    changed: &Path,
    warnings: &mut Vec<Warning>,
    warnings_seen: &mut std::collections::HashSet<no_mistakes_core::tests::WarningKey>,
) {
    for warning in angular_warnings(graph, root, changed) {
        if warnings_seen.insert(no_mistakes_core::tests::warning_key(&warning)) {
            warnings.push(warning);
        }
    }
}

pub fn push_deleted_angular_warnings(
    graph: &DepGraph,
    root: &Path,
    deleted: &[PathBuf],
    warnings: &mut Vec<Warning>,
    warnings_seen: &mut std::collections::HashSet<no_mistakes_core::tests::WarningKey>,
) {
    for path in deleted {
        push_angular_warnings(graph, root, path, warnings, warnings_seen);
    }
}

/// Warn about a manifest that cannot be read, or a test build that cannot be
/// resolved, when the changed file could be affected by either. An unread
/// manifest adds no replacement edge; an unresolved build follows every
/// replacement array of the build target it names.
pub fn angular_warnings(graph: &DepGraph, root: &Path, changed: &Path) -> Vec<Warning> {
    let changed = normalize_path(changed);
    let data = graph.angular();
    let workspace = data.workspace();
    let mut warnings = Vec::new();
    for manifest in &workspace.unreadable {
        if manifest
            .manifest
            .parent()
            .is_some_and(|dir| changed.starts_with(dir))
        {
            let file = relative_slash_path(root, &manifest.manifest);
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
            workspace: build_workspace,
            project,
            target,
            reason,
        } = &run.build
        else {
            continue;
        };
        let touches = data.sets().iter().any(|set| {
            &set.variant.workspace == build_workspace
                && &set.variant.project == project
                && &set.variant.target == target
                && set.entries.iter().any(|entry| entry.with == changed)
        });
        if touches {
            let file = relative_slash_path(root, &changed);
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
    let deleted = normalize_path(deleted);
    let start = NodeId::file(&deleted);
    let rel_deleted = relative_path(root, &deleted);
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
