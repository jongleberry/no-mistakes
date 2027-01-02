// A workspace condition or a sibling alias can emit the same file edge.
type EmittedAliases = FxHashSet<(usize, PathBuf)>;
type AliasSites = FxHashMap<(PathBuf, PathBuf), FxHashSet<u32>>;

struct SetupMaterialization {
    edges: Vec<CanonicalEdge<NodeId, EdgeKind>>,
    setup_targets: Vec<FxHashSet<PathBuf>>,
    emitted_aliases: Vec<EmittedAliases>,
    known_files: crate::fx::PathSet,
}

struct AliasWithdrawalCtx<'a> {
    project_sites: &'a [AliasSites],
    all_tests: &'a FxHashSet<PathBuf>,
    setup_targets: &'a [FxHashSet<PathBuf>],
}

impl DepGraph {
    /// Withdraw a base `module-url` resource edge only when every call site is
    /// `module-url`, no test reaches `source`, every setup/config project that
    /// reaches `source` covers all URL sites and emitted an import for every
    /// alias to `target`, and no non-covered base-graph consumer reaches `source`.
    fn superseded_alias_resource_edges(
        &self,
        setup_targets: &[FxHashSet<PathBuf>],
        emitted_aliases: &[EmittedAliases],
        known_files: &crate::fx::PathSet,
    ) -> Vec<CanonicalEdge<NodeId, EdgeKind>> {
        use crate::codebase::ts_resolver::normalize_path;
        let mut project_sites = Vec::with_capacity(self.vitest_setup_projects.len());
        let mut candidates = FxHashSet::default();
        let mut all_tests = FxHashSet::default();
        for (project, emitted) in self.vitest_setup_projects.iter().zip(emitted_aliases) {
            all_tests.extend(project.tests.iter().map(|test| normalize_path(test)));
            // A relative Storybook replacement can resolve from different
            // importers. We cannot exclude it from any shared stub.
            if project
                .alias_replacements
                .iter()
                .any(|(_, alias)| !alias.target.is_absolute())
            {
                project_sites.push(fx_map());
                continue;
            }
            let mut sites: AliasSites = fx_map();
            let mut uncovered = FxHashSet::default();
            for (index, alias) in &project.alias_replacements {
                let target = crate::integration_tests::test_config::jest::mapper::resolve_path_with_extensions(
                    &alias.target,
                    |candidate| known_files.contains(candidate),
                )
                .unwrap_or_else(|| alias.target.clone());
                if alias.package_like || !emitted.contains(&(*index, target.clone())) {
                    uncovered.insert(target.clone());
                }
                if let Some(site) = &alias.site {
                    let key = (site.source.clone(), target);
                    candidates.insert(key.clone());
                    sites.entry(key).or_default().insert(site.start);
                }
            }
            sites.retain(|(_, target), _| !uncovered.contains(target));
            project_sites.push(sites);
        }
        let ctx = AliasWithdrawalCtx {
            project_sites: &project_sites,
            all_tests: &all_tests,
            setup_targets,
        };
        let mut removed = Vec::new();
        for key in candidates {
            if self.can_withdraw_alias_resource(&key, &ctx) {
                let (source, target) = key;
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
        key: &(PathBuf, PathBuf),
        ctx: &AliasWithdrawalCtx<'_>,
    ) -> bool {
        let Some(details) = self.resource_edge_details.get(key) else {
            return false;
        };
        if details.is_empty() || details.iter().any(|site| site.call_kind != "module-url") {
            return false;
        }
        let reverse = self.reverse_file_closure(&key.0);
        if reverse.iter().any(|file| ctx.all_tests.contains(file)) {
            return false;
        }
        let Some(roots) = self.covered_roots(key, details, &reverse, ctx) else {
            return false;
        };
        !roots.is_empty() && self.forward_closure_within(&roots, &reverse).len() == reverse.len()
    }

    fn covered_roots(
        &self,
        key: &(PathBuf, PathBuf),
        details: &[ResourceCallSite],
        reverse: &FxHashSet<PathBuf>,
        ctx: &AliasWithdrawalCtx<'_>,
    ) -> Option<FxHashSet<PathBuf>> {
        let (source, _) = key;
        let covers = |idx: usize| {
            ctx.project_sites[idx].get(key).is_some_and(|sites| {
                details
                    .iter()
                    .all(|site| site.url_start.is_some_and(|start| sites.contains(&start)))
            })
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
