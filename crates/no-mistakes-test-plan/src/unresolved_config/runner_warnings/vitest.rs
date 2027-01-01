use super::{push_runner_warnings, TestPlan};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use std::path::PathBuf;

pub fn apply_vitest_project_warnings<'a, 'g>(
    root: &std::path::Path,
    gaps: &no_mistakes_core::integration_tests::runner_config::VitestPlanGaps,
    changes: impl Iterator<Item = &'a PathBuf>,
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
    // An unknown glob can hide another test of a changed module. It cannot
    // add coverage to a test already run by this config with no importers.
    let covered = std::cell::LazyCell::new(|| {
        let graph = graph()?;
        if graph.parse_errors().next().is_some() || gaps.unindexed_source {
            return None;
        }
        let mut changes = changes.peekable();
        changes.peek()?;
        changes
            .map(|file| {
                if !graph.contains_file(file)
                    || graph
                        .dependents_of_node(&NodeId::file(file))
                        .is_some_and(|edges| !edges.is_empty())
                {
                    return None;
                }
                let name = no_mistakes_core::tests::plan::relative_path(root, file);
                let test = plan
                    .selected_tests
                    .iter()
                    .find(|test| test.test_file == name)?;
                Some(&test.targets)
            })
            .collect::<Option<Vec<_>>>()
    });
    let hidden = |path: &std::path::Path| {
        let config = no_mistakes_core::tests::plan::relative_path(root, path);
        covered.as_ref().is_none_or(|tests| {
            tests.iter().any(|targets| {
                !targets.iter().any(|target| {
                    target.runner == "vitest"
                        && target.project.is_none()
                        && target.config.as_ref() == Some(&config)
                })
            })
        })
    };
    // A unit test can be independent of all browser projects. For a story,
    // selection in one browser project does not cover a second project's run.
    let story_hidden = std::cell::LazyCell::new(|| {
        covered.as_ref().is_none_or(|tests| {
            tests.iter().any(|targets| {
                let mut story = false;
                let mut missing = false;
                for ((path, project), incomplete) in &gaps.storybook_projects {
                    let config = no_mistakes_core::tests::plan::relative_path(root, path);
                    let selected = targets.iter().any(|target| {
                        target.runner == "vitest"
                            && target.config.as_ref() == Some(&config)
                            && (target.project.is_none() || &target.project == project)
                    });
                    story |= selected;
                    missing |= *incomplete && !selected;
                }
                story && missing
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
                "exclude" => hidden(path),
                "Storybook stories" => *story_hidden,
                "Storybook test tags" => false,
                _ => true,
            };
            "patterns"
        };
        detail.push_str(&format!("Cannot resolve all Vitest `{key}` {kind}."));
    }
    let source_gap = gaps.sources.iter().any(|(path, _)| hidden(path));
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
        let mut msg = format!("{reason}. Some patterns or imports could not be resolved.");
        if source_gap {
            msg.push_str(" Run the full Vitest project to cover missed tests.");
        }
        (path.as_path(), *line, msg)
    });
    push_runner_warnings(root, entries, source_gap.then_some(reason), plan);
}
