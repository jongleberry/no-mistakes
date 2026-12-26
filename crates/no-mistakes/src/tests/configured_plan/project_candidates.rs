use super::super::{Confidence, ImpactReason, SelectedTest};
use super::{relative_path, DiscoveredTests};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type ProjectKey<'a> = (Option<&'a str>, Option<&'a str>);

type Owners<'a> = BTreeMap<&'a Path, Vec<(Option<&'a str>, Option<&'a str>, bool)>>;

// Scope and nested configs can hide just one owner of a shared test.
// Index the target identities once for projects with overlapping matches.
pub(super) fn project_owners<'a>(
    root: &Path,
    graph: &'a crate::codebase::dependencies::graph::DepGraph,
    discovered: &DiscoveredTests,
) -> (Owners<'a>, Owners<'a>) {
    let targets = discovered
        .targets_by_path
        .iter()
        .flat_map(|(test, targets)| {
            targets
                .iter()
                .map(move |target| (test, &target.config, &target.project))
        })
        .collect::<std::collections::HashSet<_>>();
    let mut hidden = Owners::new();
    let mut direct = Owners::new();
    for (owner, _) in graph.playwright_setup_projects() {
        for test in &owner.tests {
            let owners = if owner.any_folder_tests.contains(test)
                || !targets.contains(&(test, &owner.config, &owner.runner_project))
            {
                &mut hidden
            } else {
                &mut direct
            };
            owners.entry(test).or_default().push((
                owner.config.as_deref(),
                owner.runner_project.as_deref(),
                !owner.matches_setup(&relative_path(root, test)),
            ));
        }
    }
    (direct, hidden)
}

// Deleted specs have no discovery target. Match their former path against
// the retained directory, inclusion and ignore patterns.
pub(super) fn deleted_owners<'a>(
    root: &Path,
    graph: &'a crate::codebase::dependencies::graph::DepGraph,
    file: &Path,
) -> Vec<(Option<&'a str>, Option<&'a str>, bool)> {
    let relative = super::relative_path(root, file);
    graph
        .playwright_setup_projects()
        .filter_map(|(owner, setup)| {
            let name = owner.runner_project.as_deref();
            let regex_match = setup.patterns.as_ref().is_some_and(|patterns| {
                if owner.scope.is_none() {
                    return patterns.may_match(file);
                }
                owner
                    .scope
                    .as_deref()
                    .is_none_or(|scope| scope == "." || Path::new(&relative).starts_with(scope))
                    && patterns.test_match.regex_matches(file)
            });
            let ignored = owner.filter.excludes(&relative)
                || setup
                    .patterns
                    .as_ref()
                    .is_some_and(|p| p.test_ignore.regex_matches(file));
            (!ignored && (owner.filter.includes(&relative) || regex_match)).then_some((
                owner.config.as_deref(),
                name,
                !setup.certain,
            ))
        })
        .collect()
}

#[derive(Default)]
pub(super) struct AffectedProjects<'a> {
    pub(super) files: BTreeMap<ProjectKey<'a>, BTreeSet<&'a PathBuf>>,
}

impl AffectedProjects<'_> {
    pub(super) fn candidates(
        self,
        root: &Path,
        graph: &crate::codebase::dependencies::graph::DepGraph,
        discovered: &DiscoveredTests,
        via: &str,
        confidence: Confidence,
    ) -> Vec<SelectedTest> {
        let affected = self.files;
        if affected.is_empty() {
            return Vec::new();
        }
        let mut selected = Vec::new();
        let mut starts = BTreeMap::<_, BTreeSet<_>>::new();
        for (project, _) in graph.playwright_setup_projects() {
            let key = (project.config.as_deref(), project.runner_project.as_deref());
            let Some(files) = affected.get(&key) else {
                continue;
            };
            let paths: Box<dyn Iterator<Item = &PathBuf>> = if project.any_folder_tests.is_empty() {
                Box::new(project.tests.iter())
            } else {
                Box::new(graph.unconfirmed_playwright_tests(project))
            };
            for path in paths {
                // A spec cannot depend on itself through an uncertain owner.
                let inputs = files.iter().copied().filter(|file| *file != path);
                for file in inputs.clone() {
                    starts.entry(file).or_default().insert(path);
                }
                let test_file = relative_path(root, path);
                if inputs.clone().next().is_none() || !discovered.allows_fallback(&test_file) {
                    continue;
                }
                let target = crate::codebase::test_discovery::playwright_fallback_target(
                    key.0, key.1, &test_file,
                );
                let reasons = inputs
                    .map(|file| {
                        let changed_file = relative_path(root, file);
                        ImpactReason {
                            path: vec![changed_file.clone(), test_file.clone()],
                            changed_file,
                            via: vec![via.into()],
                            via_details: vec![None],
                        }
                    })
                    .collect();
                selected.push(SelectedTest {
                    kind: None,
                    native_scope: Default::default(),
                    test_file,
                    confidence,
                    reasons,
                    targets: vec![target],
                });
            }
        }
        selected.extend(super::project_traversal::continuation(
            root, graph, discovered, starts, via, confidence,
        ));
        selected
    }
}
