use super::generic::build_globset;
use crate::prepared_plan::PreparedTestPlanRequest;
use anyhow::Result;
use globset::GlobSet;
use no_mistakes_core::codebase::dependencies::{EdgeKind, NodeId};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

/// True when some changed file would reach reverse entrypoint traversal in
/// `generic_checks`: not `always`, not excluded, not matched by `include`, and
/// not matched directly by the `entrypoints` globs. A glob that fails to build
/// answers true so `generic_checks` reports the error as before.
pub(super) fn needs_entrypoint_traversal(
    config: &NoMistakesConfig,
    changed_files: &[String],
) -> bool {
    config
        .checks
        .commands
        .iter()
        .filter(|def| !def.entrypoints.is_empty() && !def.always)
        .any(|def| {
            let (Ok(include), Ok(exclude), Ok(entrypoints)) = (
                build_globset(&def.include),
                build_globset(&def.exclude),
                build_globset(&def.entrypoints),
            ) else {
                return true;
            };
            let is_match = |set: &Option<GlobSet>, file: &str| {
                set.as_ref().is_some_and(|set| set.is_match(file))
            };
            changed_files.iter().any(|file| {
                !is_match(&exclude, file)
                    && !is_match(&include, file)
                    && !is_match(&entrypoints, file)
            })
        })
}

pub(super) struct EntrypointReachability<'a> {
    request: Option<&'a PreparedTestPlanRequest>,
    missing: &'a BTreeSet<String>,
    paths_by_rel: HashMap<String, PathBuf>,
    reachable_cache: HashMap<String, Vec<String>>,
    deleted_importers: Option<BTreeMap<PathBuf, BTreeSet<PathBuf>>>,
}

impl<'a> EntrypointReachability<'a> {
    pub(super) fn new(
        request: Option<&'a PreparedTestPlanRequest>,
        missing: &'a BTreeSet<String>,
    ) -> Self {
        let paths_by_rel = request.map_or_else(HashMap::new, |request| {
            request
                .collected
                .files
                .iter()
                .map(|path| (relative_slash_path(&request.root, path), path.clone()))
                .collect()
        });
        Self {
            request,
            missing,
            paths_by_rel,
            reachable_cache: HashMap::new(),
            deleted_importers: None,
        }
    }

    pub(super) fn matches_entrypoint(
        &mut self,
        changed_file: &str,
        entrypoints: &GlobSet,
    ) -> Result<bool> {
        if entrypoints.is_match(changed_file) {
            return Ok(true);
        }
        let Some((request, start_path)) = self
            .request
            .and_then(|req| self.paths_by_rel.get(changed_file).map(|path| (req, path)))
        else {
            return Ok(false);
        };
        if !self.reachable_cache.contains_key(changed_file) {
            if self.missing.contains(changed_file) && self.deleted_importers.is_none() {
                let deleted = self
                    .missing
                    .iter()
                    .filter_map(|file| self.paths_by_rel.get(file))
                    .cloned();
                self.deleted_importers = Some(request.deleted_import_dependents(deleted)?);
            }
            let importers = self
                .deleted_importers
                .as_ref()
                .and_then(|index| index.get(&normalize_path(start_path)));
            let reachable = compute_reachable_files(request, start_path, importers)?;
            self.reachable_cache
                .insert(changed_file.to_string(), reachable);
        }
        Ok(self.reachable_cache[changed_file]
            .iter()
            .any(|path| entrypoints.is_match(path)))
    }
}

fn compute_reachable_files(
    request: &PreparedTestPlanRequest,
    start_path: &Path,
    deleted_importers: Option<&BTreeSet<PathBuf>>,
) -> Result<Vec<String>> {
    let graph = request.graph()?;
    let start = NodeId::file(normalize_path(start_path));
    let mut visited = HashSet::from([start.clone()]);
    let mut queue = VecDeque::from([start]);
    let mut reached = Vec::new();
    for importer in deleted_importers.into_iter().flatten() {
        let node = NodeId::file(normalize_path(importer));
        if visited.insert(node.clone()) {
            reached.push(relative_slash_path(&request.root, importer));
            queue.push_back(node);
        }
    }
    while let Some(node) = queue.pop_front() {
        let Some(neighbors) = graph.dependents_of_node(&node) else {
            continue;
        };
        for (target, kind) in neighbors {
            if !is_entrypoint_reverse_edge(*kind)
                || graph.is_test_plan_queue_edge(target, &node, *kind)
                || !visited.insert(target.clone())
            {
                continue;
            }
            if let NodeId::File(path) = target {
                reached.push(relative_slash_path(&request.root, path));
            }
            queue.push_back(target.clone());
        }
    }
    Ok(reached)
}

fn is_entrypoint_reverse_edge(kind: EdgeKind) -> bool {
    !matches!(
        kind,
        EdgeKind::VitestSetup(_)
            | EdgeKind::PlaywrightProjectDependency
            | EdgeKind::WorkflowJob
            | EdgeKind::WorkflowStep
            | EdgeKind::WorkflowNeeds
            | EdgeKind::WorkflowUses
            | EdgeKind::WorkflowRun
            | EdgeKind::WorkflowArtifact
            | EdgeKind::CiInvocation
    )
}
