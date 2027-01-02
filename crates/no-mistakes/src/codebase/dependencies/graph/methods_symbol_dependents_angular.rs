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
        let reverse = self.traversal_edges().reverse_view();
        let Some(neighbors) = reverse.reverse_neighbors(&NodeId::file(file)) else {
            return;
        };
        let mut grouped: BTreeMap<
            (PathBuf, crate::codebase::angular_workspace::BuildVariant),
            FxHashSet<PathBuf>,
        > = BTreeMap::new();
        for (importer, kind) in neighbors {
            if *kind != EdgeKind::AngularFileReplacement {
                continue;
            }
            let Some(importer_path) = importer.as_file() else {
                continue;
            };
            if excluded.contains(importer_path) {
                continue;
            }
            for prov in self.angular.provenance(importer_path, file) {
                grouped
                    .entry((prov.original.clone(), prov.variant.clone()))
                    .or_default()
                    .insert(importer_path.to_path_buf());
            }
        }
        let follow_imports = allowed.is_none_or(|kinds| kinds.contains(&EdgeKind::Import));
        for ((original, variant), importers) in grouped {
            let mut depth1_users = Vec::new();
            let mut barrel_seeds: Vec<(Arc<Path>, Arc<str>)> = Vec::new();
            let orig_arc = intern_node_path(&original);
            let sym_arc = intern_node_str(symbol);
            for (importer, local, is_reexport) in
                symbol_index.importers_of(&orig_arc, &sym_arc).into_iter().flatten()
            {
                if !importers.contains(importer.as_ref()) {
                    continue;
                }
                let node = NodeId::file(importer.as_ref());
                merge_symbol_dependent(
                    entries,
                    NodeEntry {
                        node: node.clone(),
                        depth: 1,
                        via: vec![EdgeKind::AngularFileReplacement],
                        roles: ImportRoles::EMPTY,
                    },
                );
                if *is_reexport {
                    barrel_seeds.push((Arc::clone(importer), Arc::clone(local)));
                } else {
                    depth1_users.push(node);
                }
            }
            for (reader, _kind) in symbol_index.readers_of(&orig_arc, &sym_arc) {
                if !importers.contains(reader.as_ref()) {
                    continue;
                }
                let node = NodeId::file(reader.as_ref());
                merge_symbol_dependent(
                    entries,
                    NodeEntry {
                        node: node.clone(),
                        depth: 1,
                        via: vec![EdgeKind::AngularFileReplacement],
                        roles: ImportRoles::EMPTY,
                    },
                );
                depth1_users.push(node);
            }
            for (barrel, exported, _kind) in symbol_index.star_barrels_of(&orig_arc, &sym_arc) {
                if !importers.contains(barrel.as_ref()) {
                    continue;
                }
                let node = NodeId::file(barrel.as_ref());
                merge_symbol_dependent(
                    entries,
                    NodeEntry {
                        node,
                        depth: 1,
                        via: vec![EdgeKind::AngularFileReplacement],
                        roles: ImportRoles::EMPTY,
                    },
                );
                barrel_seeds.push((Arc::clone(barrel), Arc::clone(exported)));
            }
            let mut depth2_users = Vec::new();
            if follow_imports && max_depth.is_none_or(|max| max >= 2) {
                for (barrel, exported) in barrel_seeds {
                    let mut sub =
                        self.symbol_importers(&barrel, &exported, allowed, symbol_index, excluded);
                    sub.barrels
                        .retain(|node, _| !sub.users.contains_key(node));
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
                                },
                            );
                        }
                    }
                    depth2_users.extend(sub.users.into_keys());
                    depth2_users.extend(onward.into_keys().map(|n| n));
                }
            }
            let role_view = EdgeRoleView::reverse(self)
                .scoped(angular_edges::ReplacementScope::Only(&variant));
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
}
