//! Babel transforms imports and setup modules too. Start from modules whose
//! transform inputs changed and use the prepared graph to find their tests.
use super::{relative_path, DepGraph, DiscoveredTests, NodeId, Path, PathBuf, TestFramework};
use no_mistakes_core::integration_tests::test_config::jest::babel::lookup::{RC, ROOT};
use no_mistakes_core::tests::{
    configured_plan_candidates::bfs_path_find_set_from, plan::import_deletions,
    prepared_plan::PreparedTestPlanRequest,
};
use no_mistakes_testing_engine::vitest_project_merge::TransformInputs;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

type Key = (PathBuf, String, Option<String>);

struct Changes<'a> {
    root: &'a Path,
    graph: &'a DepGraph,
    changed: HashSet<PathBuf>,
    deleted: HashSet<PathBuf>,
    manifests: BTreeSet<PathBuf>,
    dependencies: HashMap<String, Vec<PathBuf>>,
}

impl Changes<'_> {
    fn affected(&mut self, inputs: &TransformInputs) -> BTreeSet<String> {
        let mut matches = BTreeSet::new();
        for raw in &inputs.files {
            let path = super::resolve_config_path(self.root, raw);
            if self.changed.contains(&path) || self.deleted.contains(&path) {
                matches.insert(raw.clone());
            }
            if path.extension().is_none() {
                for ext in ["js", "json", "cjs", "mjs", "ts"] {
                    let candidate = path.with_extension(ext);
                    if self.deleted.contains(&candidate) {
                        matches.insert(relative_path(self.root, &candidate));
                    }
                }
            }
            let deps = self.dependencies.entry(raw.clone()).or_insert_with(|| {
                self.graph
                    .runtime_import_sources_with_root_mocks(&[NodeId::file(&path)], None)
                    .into_iter()
                    .filter(|p| self.changed.contains(p))
                    .collect()
            });
            matches.extend(deps.iter().map(|p| relative_path(self.root, p)));
        }
        for path in self.deleted.iter().chain(&self.manifests) {
            let Some(dir) = path.parent() else { continue };
            let root = ROOT.iter().any(|name| path.ends_with(name));
            let rc = RC.iter().any(|name| path.ends_with(name)) || self.manifests.contains(path);
            if (root && inputs.roots.iter().any(|d| d == dir))
                || (rc && inputs.relative.iter().any(|d| d == dir))
            {
                matches.insert(relative_path(self.root, path));
            }
        }
        matches
    }
}

pub(super) fn affected_tests(
    prepared: &PreparedTestPlanRequest,
    graph: &DepGraph,
    changed: &HashSet<PathBuf>,
    discovered: &DiscoveredTests,
) -> BTreeMap<Key, Vec<String>> {
    let deleted = import_deletions(prepared)
        .into_iter()
        .collect::<HashSet<_>>();
    let manifests = changed
        .iter()
        .chain(&deleted)
        .filter(|p| p.ends_with("package.json") && prepared.previous_babel_key(p))
        .cloned()
        .collect();
    let mut impact = Changes {
        root: &prepared.root,
        graph,
        changed: changed.clone(),
        deleted,
        manifests,
        dependencies: HashMap::new(),
    };
    let mut by_test = BTreeMap::<Key, Vec<String>>::new();
    for project in prepared
        .setup_projects(TestFramework::Jest)
        .unwrap_or_default()
    {
        let (Some(jest), Some(command)) = (&project.jest, project.command_config()) else {
            continue;
        };
        let mut cache = HashMap::new();
        let mut starts = BTreeMap::<String, Vec<NodeId>>::new();
        for (file, inputs) in &jest.transform_inputs {
            let affected = cache
                .entry(std::sync::Arc::as_ptr(inputs))
                .or_insert_with(|| impact.affected(inputs));
            for path in affected.iter() {
                starts
                    .entry(path.clone())
                    .or_default()
                    .push(NodeId::file(file));
            }
        }
        if starts.is_empty() {
            continue;
        }
        let setups: HashSet<_> = project
            .vitest_setup
            .iter()
            .filter_map(|s| s.resolved_path.clone())
            .collect();
        let targets = discovered.tests.iter().chain(&setups).cloned().collect();
        for (path, modules) in starts {
            let (hits, _) = bfs_path_find_set_from(graph, &modules, &targets);
            let affected: HashSet<_> = modules
                .iter()
                .chain(hits.iter().map(|(node, _)| node))
                .filter_map(NodeId::as_file)
                .collect();
            let setup = setups.iter().any(|s| affected.contains(s.as_path()));
            for test in &discovered.tests {
                if setup || affected.contains(test.as_path()) {
                    let key = (
                        test.clone(),
                        command.to_owned(),
                        project.runner_project_arg.clone(),
                    );
                    by_test.entry(key).or_default().push(path.clone());
                }
            }
        }
    }
    by_test
}
