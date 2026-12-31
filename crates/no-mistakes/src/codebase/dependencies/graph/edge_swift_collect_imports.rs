#[cfg(test)]
fn collect_swift_import_edges(
    facts: &crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    collect_scoped_swift_imports(facts, edges, interner, &SwiftScope::new(facts), || {});
}

fn collect_scoped_swift_imports(
    facts: &crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    scope: &SwiftScope<'_>,
    mut on_target_build: impl FnMut(),
) {
    // Import visibility depends on the complete allowed root set, including
    // local packages. Files with the same roots can share the filtered nodes.
    let SwiftScope { roots, by_file, .. } = scope;
    let mut visible: FxHashMap<(usize, &str), Vec<(&Path, NodeId)>> = fx_map();
    for file in facts.files.values() {
        let scope = by_file[file.path.as_path()];
        for import in &file.imports {
            let Some(files) = facts.files_by_target.get(import) else {
                continue;
            };
            let targets = visible.entry((scope, import)).or_insert_with(|| {
                on_target_build();
                files.iter()
                    .filter(|path| roots[scope].iter().any(|root| path.starts_with(root)))
                    .map(|path| (path.as_path(), NodeId::file_in(interner, path)))
                    .collect()
            });
            push_swift_file_edges(edges, &file.path, targets, EdgeKind::SwiftImport, interner);
        }
    }
}

fn collect_swift_reference_edges(
    facts: &crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    collect_scoped_swift_references(facts, edges, interner, &SwiftScope::new(facts));
}

fn collect_scoped_swift_references(
    facts: &crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    scope: &SwiftScope<'_>,
) {
    collect_swift_helper_edges(facts, edges, interner);
    for file in facts.files.values() {
        for reference in &file.references {
            if let Some(target_files) = facts.declarations.get(reference) {
                // Declaration paths are already unique and ordered.
                for target in target_files {
                    if target != &file.path
                        && scope.allows(&file.path, target)
                        && scope.target_visible(&file.path, target)
                    {
                        edges.push((
                            NodeId::file_in(interner, &file.path),
                            NodeId::file_in(interner, target),
                            EdgeKind::SwiftReference,
                        ));
                    }
                }
            }
        }
    }
}

/// Bare calls in a test module may refer to its own helpers. Declared
/// dependencies already have package edges. A sibling is not in scope. The full
/// builder pushes each (caller, helper) pair forward and the seeded reverse
/// builder inverts it.
fn for_each_swift_helper_edge<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    mut visit: impl FnMut(&'a Path, &'a Path),
) {
    for target in facts
        .packages
        .iter()
        .flat_map(|pkg| pkg.targets.values())
        .filter(|t| t.is_test)
    {
        let members: std::collections::HashSet<_> = target.members.iter().collect();
        for file in target
            .members
            .iter()
            .filter_map(|path| facts.files.get(path))
        {
            for call in &file.helper_calls {
                for helper in facts.declarations.get(call).into_iter().flatten() {
                    if helper != &file.path && members.contains(helper) {
                        visit(&file.path, helper);
                    }
                }
            }
        }
    }
}

fn collect_swift_helper_edges(
    facts: &crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for_each_swift_helper_edge(facts, |from, to| {
        edges.push((
            NodeId::file_in(interner, from),
            NodeId::file_in(interner, to),
            EdgeKind::SwiftReference,
        ));
    });
}
