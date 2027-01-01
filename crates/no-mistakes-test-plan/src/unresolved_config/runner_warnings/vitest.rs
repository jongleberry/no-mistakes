use super::{push_runner_warnings, TestPlan};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use std::path::PathBuf;

pub fn apply_vitest_project_warnings<'a, 'g>(
    root: &std::path::Path,
    gaps: &no_mistakes_core::integration_tests::runner_config::VitestPlanGaps,
    mut changes: impl Iterator<Item = &'a PathBuf>,
    graph: impl FnOnce() -> Option<&'g DepGraph>,
    plan: &mut TestPlan,
) {
    let message = no_mistakes_core::codebase::rules::UNRESOLVED_VITEST_PROJECTS;
    let mut entries = gaps
        .projects
        .iter()
        .map(|(path, line)| (path.as_path(), (*line, message.to_owned())))
        .collect::<std::collections::BTreeMap<_, _>>();
    // Setup dependencies already select their owners and request fallback
    // for unsafe changes. Only discovery gaps invalidate every selection.
    let mut discovery_gap = !entries.is_empty();
    // A missing story list can hide arbitrary modules and their importers.
    // A selected test with no dependents is already covered. Tag filters
    // only remove tests from our inventory, so they cannot hide candidates.
    let hidden = std::cell::LazyCell::new(|| {
        let graph = graph();
        changes.any(|file| {
            let name = no_mistakes_core::tests::plan::relative_path(root, file);
            !plan
                .selected_tests
                .iter()
                .any(|test| test.test_file == name)
                || graph.is_none_or(|graph| {
                    graph
                        .dependents_of_node(&NodeId::file(file))
                        .is_some_and(|edges| !edges.is_empty())
                })
        })
    });
    for (path, key) in &gaps.patterns {
        let (_, detail) = entries
            .entry(path.as_path())
            .or_insert_with(|| (1, String::new()));
        if !detail.is_empty() {
            detail.push(' ');
        }
        let kind = if matches!(*key, "setupFiles" | "globalSetup") {
            "entries"
        } else {
            discovery_gap |= match *key {
                "Storybook stories" => *hidden,
                "Storybook test tags" => false,
                _ => true,
            };
            "patterns"
        };
        detail.push_str(&format!("Cannot resolve all Vitest `{key}` {kind}."));
    }
    push_runner_warnings(
        root,
        entries
            .into_iter()
            .map(|(path, (line, text))| (path, line, text)),
        discovery_gap.then_some("Vitest projects could not be resolved statically"),
        plan,
    );
    let reason = "Vitest includeSource discovery is incomplete";
    let entries = gaps.sources.iter().map(|(path, line)| {
        let msg = format!("{reason}. Some patterns or imports could not be resolved. Run the full Vitest project to cover missed tests.");
        (path.as_path(), *line, msg)
    });
    push_runner_warnings(root, entries, Some(reason), plan);
}
