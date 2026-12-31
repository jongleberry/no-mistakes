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
    let mut specs = BTreeMap::<_, BTreeSet<String>>::new();
    for (pages, navigations) in missing {
        let pages: Vec<_> = pages.iter().map(NodeId::file).collect();
        let used = graph.barrel_aware_reachable_files(&pages);
        if !changed_files.iter().any(|file| used.contains(file)) {
            continue;
        }
        for navigation in navigations {
            specs
                .entry((
                    navigation.helper.as_deref(),
                    relative_path(root, &navigation.file),
                    navigation.line,
                ))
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
            message: format!("Cannot determine whether {receiver} changes the project page. Use a statically bound test and literal options."),
        });
    let mut warnings = Vec::new();
    let mut grouped = BTreeMap::<_, Vec<_>>::new();
    for ((helper, file, line), names) in specs {
        if let (Some(name), Some(line)) = (helper, line) {
            grouped.entry(name).or_default().push((file, line, names));
        } else {
            warnings.push(warning(file, line, &names, None));
        }
    }
    for (name, calls) in grouped {
        let locations = (calls.len() > 1).then(|| {
            let call_locations = calls
                .iter()
                .map(|(file, line, _)| format!("{file}:{line}"))
                .collect::<Vec<_>>()
                .join(", ");
            format!("`{name}` at {call_locations}")
        });
        let names = calls
            .iter()
            .flat_map(|(_, _, names)| names.iter().cloned())
            .collect();
        warnings.push(warning(
            calls[0].0.clone(),
            Some(calls[0].1),
            &names,
            locations,
        ));
    }
    warnings.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    warnings.into_iter()
        .chain(suites)
        .chain(graph.playwright_navigations().limited.iter()
            .filter(|spec| discovered.contains(spec.as_path()))
            .map(|spec| Warning {
                r#type: "playwright-navigation-unresolved".into(),
                file: relative_path(root, spec),
                line: None,
                message: format!("Navigation analysis reached the {}-function limit. Run this spec because it may open other pages.", no_mistakes_playwright::navigation::FUNCTION_LIMIT),
            }))
        .collect()
}

fn warning(
    file: String,
    line: Option<u32>,
    specs: &BTreeSet<String>,
    locations: Option<String>,
) -> Warning {
    let call = locations.as_deref().unwrap_or("this navigation call");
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
                "Cannot read the whole URL passed to {call}, so the plan may be missing {names}. Pass a root-relative path as a string literal or a constant that static code defines."
            ),
            None => format!(
                "This file does not parse, so the pages it opens are not known and the plan may be missing {names}. Fix the syntax error."
            ),
        },
        file,
        line,
    }
}

/// A limit gives no evidence for any particular route edge. Keep the test
/// independently of graph reachability, with its configured runner targets.
pub(crate) fn limited_candidates(
    root: &Path,
    graph: &DepGraph,
    discovered: &DiscoveredTests,
) -> Vec<SelectedTest> {
    use crate::tests::Confidence;
    let limited = &graph.playwright_navigations().limited;
    if limited.is_empty() {
        return Vec::new();
    }
    discovered
        .tests
        .iter()
        .filter(|spec| limited.contains(*spec))
        .map(|spec| {
            let test_file = relative_path(root, spec);
            SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file,
                confidence: Confidence::Low,
                // Both unaccounted fallback and impacted-checks use every
                // reason as proof of coverage. The warning explains this pick.
                reasons: Vec::new(),
                targets: discovered
                    .targets_by_path
                    .get(spec)
                    .cloned()
                    .unwrap_or_default(),
            }
        })
        .collect()
}
