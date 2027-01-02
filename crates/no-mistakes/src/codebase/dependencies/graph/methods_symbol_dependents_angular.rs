type ReplacementImporterGroups =
    BTreeMap<(PathBuf, crate::codebase::angular_workspace::BuildVariant), FxHashSet<PathBuf>>;
type BarrelSeed = (Arc<Path>, Arc<str>);

impl DepGraph {
    /// Seed `dependents <replacement-file>#<symbol>` from the symbol importers
    /// of each original file replaced by `file`, keeping each variant's onward
    /// traversal isolated to that single build.
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors dependents_of_symbol_excluding_files parameters directly"
    )]
    fn add_angular_replacement_symbol_dependents(
        &self,
        file: &Path,
        symbol: &str,
        max_depth: Option<usize>,
        allowed: Option<&HashSet<EdgeKind>>,
        symbol_index: &SymbolIndex,
        excluded: &HashSet<PathBuf>,
        entries: &mut FxHashMap<NodeId, NodeEntry>,
    ) {
        if !self.angular.has_edges()
            || allowed.is_some_and(|kinds| !kinds.contains(&EdgeKind::AngularFileReplacement))
        {
            return;
        }
        let grouped = self.grouped_replacement_importers(file, excluded);
        let follow_imports = allowed.is_none_or(|kinds| kinds.contains(&EdgeKind::Import));
        let reverse = self.traversal_edges().reverse_view();
        for ((original, variant), importers) in grouped {
            let (depth1_users, barrel_seeds) = self.direct_replacement_symbol_seeds(
                &original,
                symbol,
                &importers,
                symbol_index,
                entries,
            );
            let depth2_users = if follow_imports && max_depth.is_none_or(|max| max >= 2) {
                self.barrel_replacement_symbol_users(
                    barrel_seeds,
                    max_depth,
                    allowed,
                    symbol_index,
                    excluded,
                    entries,
                )
            } else {
                Vec::new()
            };
            let role_view =
                EdgeRoleView::reverse(self).scoped(angular_edges::ReplacementScope::Only(&variant));
            for (mut starts, depth) in [(depth1_users, 1), (depth2_users, 2)] {
                if starts.is_empty() || max_depth.is_some_and(|max| depth >= max) {
                    continue;
                }
                starts.sort();
                starts.dedup();
                let remaining = max_depth.map(|max| max.saturating_sub(depth));
                for mut entry in bfs_excluding_files(
                    &starts,
                    reverse,
                    remaining,
                    allowed,
                    excluded,
                    Some(role_view),
                ) {
                    entry.depth += depth;
                    merge_symbol_dependent(entries, entry);
                }
            }
        }
    }

    fn grouped_replacement_importers(
        &self,
        file: &Path,
        excluded: &HashSet<PathBuf>,
    ) -> ReplacementImporterGroups {
        let mut grouped: ReplacementImporterGroups = BTreeMap::new();
        let reverse = self.traversal_edges().reverse_view();
        for (importer, kind) in reverse
            .reverse_neighbors(&NodeId::file(file))
            .into_iter()
            .flatten()
        {
            let Some(importer_path) = importer.as_file().filter(|path| {
                *kind == EdgeKind::AngularFileReplacement && !excluded.contains(*path)
            }) else {
                continue;
            };
            for prov in self.angular.provenance(importer_path, file) {
                grouped
                    .entry((prov.original.clone(), prov.variant.clone()))
                    .or_default()
                    .insert(importer_path.to_path_buf());
            }
        }
        grouped
    }

    fn direct_replacement_symbol_seeds(
        &self,
        original: &Path,
        symbol: &str,
        importers: &FxHashSet<PathBuf>,
        symbol_index: &SymbolIndex,
        entries: &mut FxHashMap<NodeId, NodeEntry>,
    ) -> (Vec<NodeId>, Vec<BarrelSeed>) {
        let mut depth1_users = Vec::new();
        let mut barrel_seeds = Vec::new();
        let orig_arc = intern_node_path(original);
        let sym_arc = intern_node_str(symbol);
        let mut record = |path: &Path| {
            let node = NodeId::file(path);
            merge_symbol_dependent(
                entries,
                NodeEntry {
                    node: node.clone(),
                    depth: 1,
                    via: vec![EdgeKind::AngularFileReplacement],
                    roles: ImportRoles::EMPTY,
                    uncertain: false,
                },
            );
            node
        };
        for (importer, local, is_reexport) in symbol_index
            .importers_of(&orig_arc, &sym_arc)
            .into_iter()
            .flatten()
            .filter(|(importer, _, _)| importers.contains(importer.as_ref()))
        {
            let node = record(importer.as_ref());
            if *is_reexport {
                barrel_seeds.push((Arc::clone(importer), Arc::clone(local)));
            } else {
                depth1_users.push(node);
            }
        }
        for (reader, _) in symbol_index
            .readers_of(&orig_arc, &sym_arc)
            .filter(|(reader, _)| importers.contains(reader.as_ref()))
        {
            depth1_users.push(record(reader.as_ref()));
        }
        for (barrel, exported, _) in symbol_index
            .star_barrels_of(&orig_arc, &sym_arc)
            .filter(|(barrel, _, _)| importers.contains(barrel.as_ref()))
        {
            record(barrel.as_ref());
            barrel_seeds.push((Arc::clone(barrel), Arc::clone(exported)));
        }
        (depth1_users, barrel_seeds)
    }

    fn barrel_replacement_symbol_users(
        &self,
        barrel_seeds: Vec<BarrelSeed>,
        max_depth: Option<usize>,
        allowed: Option<&HashSet<EdgeKind>>,
        symbol_index: &SymbolIndex,
        excluded: &HashSet<PathBuf>,
        entries: &mut FxHashMap<NodeId, NodeEntry>,
    ) -> Vec<NodeId> {
        let mut depth2_users = Vec::new();
        for (barrel, exported) in barrel_seeds {
            let mut sub =
                self.symbol_importers(&barrel, &exported, allowed, symbol_index, excluded);
            sub.barrels.retain(|node, _| !sub.users.contains_key(node));
            let onward = self.barrel_dependents(&mut sub, allowed, symbol_index, excluded);
            for (starts, depth) in [(&sub.users, 2), (&sub.barrels, 2), (&onward, 3)] {
                if max_depth.is_some_and(|max| depth > max) {
                    continue;
                }
                for (node, via) in starts {
                    let roles = sub.roles.get(node).copied().unwrap_or_default();
                    merge_symbol_dependent(
                        entries,
                        NodeEntry {
                            node: node.clone(),
                            depth,
                            via: via.clone(),
                            roles,
                            uncertain: false,
                        },
                    );
                }
            }
            depth2_users.extend(sub.users.into_keys());
            depth2_users.extend(onward.into_keys());
        }
        depth2_users
    }
}
