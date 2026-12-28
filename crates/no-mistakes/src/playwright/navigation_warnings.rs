use crate::codebase::dependencies::graph::{DepGraph, NodeId};
use crate::codebase::playwright_hooks::UnreadNavigation;
use crate::codebase::test_discovery::DiscoveredTests;
use crate::tests::plan::relative_path;
use crate::tests::{SelectedTest, Warning};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// How many specs one warning names.
const NAMED_SPECS: usize = 3;

/// Report each navigation whose URL is not readable, when it can be the reason
/// that the plan leaves out a spec. That needs a changed file that some page the
/// navigation can open uses. Also report unresolved suite settings in every
/// discovered spec, independent of selection and changed files.
pub(crate) fn for_selection(
    root: &Path,
    graph: &DepGraph,
    changed_files: &[PathBuf],
    discovered: &DiscoveredTests,
    selected: &[SelectedTest],
) -> Vec<Warning> {
    let selected: HashSet<&str> = selected.iter().map(|test| &*test.test_file).collect();
    let discovered: HashSet<&Path> = discovered.tests.iter().map(PathBuf::as_path).collect();
    let mut missing: BTreeMap<&Vec<PathBuf>, Vec<&UnreadNavigation>> = BTreeMap::new();
    for navigation in &graph.playwright_navigations().unread {
        if discovered.contains(navigation.spec.as_path())
            && !selected.contains(&*relative_path(root, &navigation.spec))
        {
            missing
                .entry(&navigation.pages)
                .or_default()
                .push(navigation);
        }
    }
    let mut specs: BTreeMap<(String, Option<u32>), BTreeSet<String>> = BTreeMap::new();
    for (pages, navigations) in missing {
        let pages: Vec<_> = pages.iter().map(NodeId::file).collect();
        let used = graph.barrel_aware_reachable_files(&pages);
        if !changed_files.iter().any(|file| used.contains(file)) {
            continue;
        }
        for navigation in navigations {
            specs
                .entry((relative_path(root, &navigation.file), navigation.line))
                .or_default()
                .insert(relative_path(root, &navigation.spec));
        }
    }
    let suites = graph.playwright_navigations().uncertain_suites.iter()
        .filter(|(path, _, _)| discovered.contains(path.as_path()))
        .map(|(path, line, receiver)| Warning {
            r#type: "playwright-navigation-unresolved".into(),
            file: relative_path(root, path),
            line: Some(*line),
            message: format!("Cannot determine whether {receiver}.use changes the project page. Use a statically bound test and literal options."),
        });
    specs
        .into_iter()
        .map(|((file, line), specs)| warning(file, line, &specs))
        .chain(suites)
        .collect()
}

fn warning(file: String, line: Option<u32>, specs: &BTreeSet<String>) -> Warning {
    let mut names = specs
        .iter()
        .take(NAMED_SPECS)
        .map(|spec| format!("`{spec}`"))
        .collect::<Vec<_>>()
        .join(", ");
    if specs.len() > NAMED_SPECS {
        names.push_str(&format!(" and {} more", specs.len() - NAMED_SPECS));
    }
    Warning {
        r#type: "playwright-navigation-unresolved".into(),
        message: match line {
            Some(_) => format!(
                "Cannot read the whole URL passed to this navigation call, so the plan may be missing {names}. Pass a root-relative path as a string literal or a constant that static code defines."
            ),
            None => format!(
                "This file does not parse, so the pages it opens are not known and the plan may be missing {names}. Fix the syntax error."
            ),
        },
        file,
        line,
    }
}
