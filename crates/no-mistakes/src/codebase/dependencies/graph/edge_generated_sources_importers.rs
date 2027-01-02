struct GeneratedSourceLookup<'a> {
    parsed_imports: &'a ParsedImports<'a>,
    resolver: &'a dyn ImportResolution,
    workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    import_targets: Option<&'a ImportTargetMap>,
    jsdoc_imports: bool,
}

/// Match visible files whose unresolved imports target declared
/// `generatedSources[].outputs` (for example gitignored or not-yet-generated
/// outputs on a fresh clone). Committed outputs already resolve to a visible
/// file and link through their existing `output -> input` edges.
fn match_unresolved_output_importers<'a>(
    root: &Path,
    declarations: &[crate::config::v2::schema::GeneratedSourceConfig],
    graph_files: &GraphFiles,
    lookup: &GeneratedSourceLookup<'a>,
    output_matched_by_decl: &mut [Vec<bool>],
) -> Vec<Vec<&'a Path>> {
    let mut virtual_importers: Vec<Vec<&'a Path>> = vec![Vec::new(); declarations.len()];
    if lookup.parsed_imports.is_empty() {
        return virtual_importers;
    }
    let Some((combined_set, pattern_owners)) = build_combined_output_globset(declarations) else {
        return virtual_importers;
    };
    let mut hits: Vec<(&'a Path, Vec<usize>)> = lookup
        .parsed_imports
        .par_iter()
        .filter_map(|(importer, facts, reachable)| {
            let matched = unresolved_output_matches_for_file(
                root,
                importer,
                facts,
                reachable,
                graph_files,
                lookup,
                &combined_set,
            );
            (!matched.is_empty()).then_some((importer.as_path(), matched))
        })
        .collect();
    hits.sort_by(|left, right| crate::codebase::ts_source::cmp_os_str_paths(left.0, right.0));
    for (importer, matched_globals) in hits {
        for global_index in matched_globals {
            let (decl_index, pattern_index) = pattern_owners[global_index];
            output_matched_by_decl[decl_index][pattern_index] = true;
            virtual_importers[decl_index].push(importer);
        }
    }
    for importers in &mut virtual_importers {
        importers.dedup();
    }
    virtual_importers
}

fn build_combined_output_globset(
    declarations: &[crate::config::v2::schema::GeneratedSourceConfig],
) -> Option<(GlobSet, Vec<(usize, usize)>)> {
    let mut builder = GlobSetBuilder::new();
    let mut owners = Vec::new();
    for (decl_index, decl) in declarations.iter().enumerate() {
        for (pattern_index, pattern) in decl.outputs.iter().enumerate() {
            let glob = GlobBuilder::new(no_mistakes_rule_kernel::paths::without_dot_slash(pattern))
                .literal_separator(false)
                .build()
                .ok()?;
            builder.add(glob);
            owners.push((decl_index, pattern_index));
        }
    }
    (!owners.is_empty()).then(|| builder.build().ok().map(|set| (set, owners)))?
}

fn unresolved_output_matches_for_file(
    root: &Path,
    importer: &Path,
    facts: &TsFileFacts,
    reachable: &HashSet<crate::codebase::dependencies::extract::CallableId>,
    graph_files: &GraphFiles,
    lookup: &GeneratedSourceLookup<'_>,
    combined_set: &GlobSet,
) -> Vec<usize> {
    let mut matched = Vec::new();
    let mut scratch = Vec::new();
    let mut check = |specifier: &str, kind: ImportKind| {
        if is_import_resolved_to_visible(importer, specifier, kind, graph_files, lookup) {
            return;
        }
        let mut probe = |candidate: &Path| {
            if candidate.strip_prefix(root).is_ok() {
                let rel = no_mistakes_rule_kernel::paths::relative_slash_path(root, candidate);
                combined_set.matches_into(&rel, &mut scratch);
                matched.extend(scratch.iter().copied());
            }
        };
        for candidate in lookup.resolver.resolution_candidates(specifier, importer) {
            probe(&candidate);
        }
        if !lookup.resolver.matches_paths_alias(specifier, importer)
            && lookup
                .workspace
                .recognizes_specifier_from(specifier, importer)
        {
            let conditions = lookup.resolver.custom_conditions(importer);
            lookup.workspace.visit_candidates_before_target(
                specifier,
                (importer, conditions),
                None,
                graph_files,
                kind.into(),
                &mut probe,
            );
            let possible = lookup.resolver.possible_custom_conditions(importer);
            if !possible.is_empty() {
                lookup.workspace.visit_candidates_before_target(
                    specifier,
                    (importer, possible),
                    None,
                    graph_files,
                    kind.into(),
                    &mut probe,
                );
            }
        }
    };
    for extracted in graph_module_references(facts, lookup.jsdoc_imports) {
        for_each_import_operation(extracted, |imp| {
            if imp.computed || graph_edge_kind_for_extracted_import(imp, facts, reachable).is_none()
            {
                return;
            }
            check(&imp.specifier, imp.kind);
        });
    }
    for call in vitest_import_calls(facts) {
        if !call.computed
            && call.receiver == VitestReceiver::Direct
            && import_scope_is_reachable(call.caller, call.caller_id, facts, reachable)
        {
            check(call.specifier, ImportKind::Dynamic);
        }
    }
    matched.sort_unstable();
    matched.dedup();
    matched
}

fn is_import_resolved_to_visible(
    importer: &Path,
    specifier: &str,
    kind: ImportKind,
    graph_files: &GraphFiles,
    lookup: &GeneratedSourceLookup<'_>,
) -> bool {
    if let Some(targets) = lookup.import_targets {
        return targets
            .get(importer)
            .and_then(|file| file.get_for_kind(specifier, kind))
            .is_some_and(|target| matches!(target, ImportTarget::File(_)));
    }
    let classification =
        lookup
            .resolver
            .classify_import(specifier, importer, lookup.workspace, graph_files, kind);
    classification
        .resolver_path()
        .and_then(|path| graph_files.visible_path(path))
        .is_some()
        || classification
            .workspace_path()
            .and_then(|path| graph_files.visible_path(path))
            .is_some()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "edge_generated_sources_importers_tests.rs"]
mod edge_generated_sources_importers_tests;
