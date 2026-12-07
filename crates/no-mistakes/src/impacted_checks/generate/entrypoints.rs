use crate::codebase::dependencies::{EdgeKind, NodeId};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use anyhow::Result;
use globset::GlobSet;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

pub(super) struct EntrypointReachability<'a> {
    request: Option<&'a PreparedTestPlanRequest>,
    missing: &'a BTreeSet<String>,
    paths_by_rel: HashMap<String, PathBuf>,
    reachable_cache: HashMap<String, Vec<String>>,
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
            let reachable =
                compute_reachable_files(request, start_path, self.missing.contains(changed_file))?;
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
    is_missing: bool,
) -> Result<Vec<String>> {
    let graph = request.graph()?;
    let start = NodeId::file(normalize_path(start_path));
    let mut visited = HashSet::from([start.clone()]);
    let mut queue = VecDeque::from([start]);
    let mut reached = Vec::new();
    if is_missing {
        for importer in request.deleted_import_dependents(start_path)? {
            let node = NodeId::file(normalize_path(&importer));
            if visited.insert(node.clone()) {
                reached.push(relative_slash_path(&request.root, &importer));
                queue.push_back(node);
            }
        }
    }
    while let Some(node) = queue.pop_front() {
        let Some(neighbors) = graph.dependents_of_node(&node) else {
            continue;
        };
        for (target, kind) in neighbors {
            if !is_entrypoint_reverse_edge(*kind) || !visited.insert(target.clone()) {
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
            | EdgeKind::WorkflowJob
            | EdgeKind::WorkflowStep
            | EdgeKind::WorkflowNeeds
            | EdgeKind::WorkflowUses
            | EdgeKind::WorkflowRun
            | EdgeKind::WorkflowArtifact
            | EdgeKind::CiInvocation
    )
}
