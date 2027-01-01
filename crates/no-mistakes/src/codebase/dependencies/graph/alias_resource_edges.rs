struct SetupMaterialization {
    edges: Vec<CanonicalEdge<NodeId, EdgeKind>>,
    setup_targets: Vec<FxHashSet<PathBuf>>,
    emitted_mapped_targets: Vec<FxHashSet<PathBuf>>,
}

struct AliasWithdrawalCtx<'a> {
    project_lines: &'a [FxHashMap<(PathBuf, PathBuf), FxHashSet<usize>>],
    all_tests: &'a FxHashSet<PathBuf>,
    setup_targets: &'a [FxHashSet<PathBuf>],
    emitted_mapped_targets: &'a [FxHashSet<PathBuf>],
}

impl DepGraph {
    /// Withdraw a base `module-url` resource edge only when every call site is
    /// `module-url`, no test reaches `source`, every setup/config project that
    /// reaches `source` covers all call-site lines AND emitted a mapped import
    /// edge to `target`, and no non-covered base-graph consumer reaches `source`.
    fn superseded_alias_resource_edges(
        &self,
        setup_targets: &[FxHashSet<PathBuf>],
        emitted_mapped_targets: &[FxHashSet<PathBuf>],
    ) -> Vec<CanonicalEdge<NodeId, EdgeKind>> {
        use crate::codebase::ts_resolver::normalize_path;
        let mut project_lines = Vec::with_capacity(self.vitest_setup_projects.len());
        let mut candidates = FxHashSet::default();
        let mut all_tests = FxHashSet::default();
        for project in &self.vitest_setup_projects {
            all_tests.extend(project.tests.iter().map(|test| normalize_path(test)));
            let mut lines: FxHashMap<(PathBuf, PathBuf), FxHashSet<usize>> = fx_map();
            if !project.module_name_mapper.is_empty() {
                for site in &project.alias_resource_sites {
                    let key = (normalize_path(&site.source), normalize_path(&site.target));
                    candidates.insert(key.clone());
                    lines.entry(key).or_default().insert(site.line);
                }
            }
            project_lines.push(lines);
        }
        let ctx = AliasWithdrawalCtx {
            project_lines: &project_lines,
            all_tests: &all_tests,
            setup_targets,
            emitted_mapped_targets,
        };
        let mut removed = Vec::new();
        for (source, target) in candidates {
            if self.can_withdraw_alias_resource(&source, &target, &ctx) {
                removed.push(CanonicalEdge::new(
                    NodeId::file(source),
                    NodeId::file(target),
                    EdgeKind::Resource,
                ));
            }
        }
        removed
    }

    fn can_withdraw_alias_resource(
        &self,
        source: &PathBuf,
        target: &PathBuf,
        ctx: &AliasWithdrawalCtx<'_>,
    ) -> bool {
        let key = (source.clone(), target.clone());
        let Some(details) = self.resource_edge_details.get(&key) else {
            return false;
        };
        if details.is_empty() || details.iter().any(|site| site.call_kind != "module-url") {
            return false;
        }
        let required_lines: FxHashSet<usize> = details.iter().map(|site| site.line).collect();
        let reverse = self.reverse_file_closure(source);
        if reverse.iter().any(|file| ctx.all_tests.contains(file)) {
            return false;
        }
        let Some(roots) = self.covered_roots(source, target, &required_lines, &reverse, ctx) else {
            return false;
        };
        !roots.is_empty() && self.forward_closure_within(&roots, &reverse).len() == reverse.len()
    }

    fn covered_roots(
        &self,
        source: &PathBuf,
        target: &PathBuf,
        required_lines: &FxHashSet<usize>,
        reverse: &FxHashSet<PathBuf>,
        ctx: &AliasWithdrawalCtx<'_>,
    ) -> Option<FxHashSet<PathBuf>> {
        let key = (source.clone(), target.clone());
        let covers = |idx: usize| {
            ctx.emitted_mapped_targets[idx].contains(target)
                && ctx.project_lines[idx]
                    .get(&key)
                    .is_some_and(|lines| required_lines.iter().all(|l| lines.contains(l)))
        };
        let mut roots = FxHashSet::default();
        for (idx, targets) in ctx.setup_targets.iter().enumerate() {
            let hit: Vec<&PathBuf> = targets.iter().filter(|p| reverse.contains(*p)).collect();
            if hit.is_empty() {
                continue;
            }
            if !covers(idx) {
                return None;
            }
            roots.extend(hit.into_iter().cloned());
        }
        if roots.is_empty() && self.has_no_base_importers(source) {
            let matching = self.config_owner_projects(source);
            if !matching.is_empty() && matching.iter().all(|&idx| covers(idx)) {
                roots.insert(source.clone());
            }
        }
        Some(roots)
    }

    fn has_no_base_importers(&self, source: &PathBuf) -> bool {
        self.edges
            .reverse_neighbors(&NodeId::file(source))
            .is_none_or(|n| n.is_empty())
    }

    fn config_owner_projects(&self, source: &PathBuf) -> Vec<usize> {
        self.vitest_setup_projects
            .iter()
            .enumerate()
            .filter_map(|(idx, project)| {
                let cfg = project.config.as_deref()?;
                let path = crate::codebase::ts_resolver::normalize_path(
                    &no_mistakes_invocation::RepoPath::resolve_os_path(&self.root, cfg),
                );
                (path == *source).then_some(idx)
            })
            .collect()
    }

    fn reverse_file_closure(&self, source: &Path) -> FxHashSet<PathBuf> {
        self.walk_file_closure(vec![source.to_path_buf()], None)
    }

    fn forward_closure_within(
        &self,
        roots: &FxHashSet<PathBuf>,
        allowed: &FxHashSet<PathBuf>,
    ) -> FxHashSet<PathBuf> {
        self.walk_file_closure(roots.iter().cloned().collect(), Some(allowed))
    }

    fn walk_file_closure(
        &self,
        mut pending: Vec<PathBuf>,
        forward_within: Option<&FxHashSet<PathBuf>>,
    ) -> FxHashSet<PathBuf> {
        let mut seen: FxHashSet<PathBuf> = pending.iter().cloned().collect();
        while let Some(current) = pending.pop() {
            let neighbors = match forward_within {
                Some(_) => self.edges.forward_neighbors(&NodeId::file(&current)),
                None => self.edges.reverse_neighbors(&NodeId::file(&current)),
            };
            let Some(neighbors) = neighbors else {
                continue;
            };
            for (neighbor, _) in &neighbors {
                if let NodeId::File(path) = neighbor {
                    let next = crate::codebase::ts_resolver::normalize_path(path);
                    let allowed = forward_within.is_none_or(|set| set.contains(&next));
                    if allowed && seen.insert(next.clone()) {
                        pending.push(next);
                    }
                }
            }
        }
        seen
    }
}
