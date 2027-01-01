fn emit_lang_edges(
    facts: &LangFactMap,
    import_kind: EdgeKind,
    ref_kind: EdgeKind,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    correspondence: Option<&crate::codebase::lang_frontends::CorrespondenceFacts>,
) {
    emit_selected_lang_edges(facts, Some(import_kind), ref_kind, edges, interner, correspondence);
}

fn emit_selected_lang_edges(
    facts: &LangFactMap,
    import_kind: Option<EdgeKind>,
    ref_kind: EdgeKind,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    correspondence: Option<&crate::codebase::lang_frontends::CorrespondenceFacts>,
) {
    if ref_kind == EdgeKind::DartReference {
        return emit_dart_edges(facts, edges, interner);
    }
    if let Some(symbols) = correspondence {
        match ref_kind {
            EdgeKind::KotlinReference => {
                emit_kotlin_function_edges(facts, symbols, edges, interner);
            }
            EdgeKind::JavaReference => {
                emit_java_qualified_subject_edges(facts, symbols, edges, interner);
            }
            _ => {}
        }
    }
    let mut references = ReferenceEmitter {
        targets: ReferenceTargets::new(facts, interner, ref_kind),
        visible: vec![usize::MAX; facts.files.len()],
        emitted: vec![usize::MAX; facts.files.len()],
        reached_mod: vec![usize::MAX; facts.files.len()],
        match_rows: Vec::new(),
        kind: ref_kind,
        correspondence: None,
    };
    for (source, file) in facts.files.values().enumerate() {
        if let Some(import_kind) = import_kind {
            let imports = if import_kind == EdgeKind::PhpUse {
                &file.path_modules
            } else {
                &file.imports
            };
            for import in imports {
                let modules = imported_modules(facts, file, import, import_kind).into_iter();
                for targets in modules.filter_map(|module| facts.files_by_module.get(module)) {
                    let scoped: std::collections::BTreeSet<_> = targets
                        .iter()
                        .filter(|target| {
                            if import_kind == EdgeKind::PythonImport
                                && targets.len() > 1
                                && targets.contains(&target.with_extension("").join("__init__.py"))
                            {
                                return false;
                            }
                            (correspondence.is_some()
                                && targets.len() == 1
                                && matches!(
                                    import_kind,
                                    EdgeKind::PythonImport | EdgeKind::PhpUse | EdgeKind::RubyRequire
                                ))
                                || matches!(
                                    import_kind,
                                    EdgeKind::GoImport
                                        | EdgeKind::JavaImport
                                        | EdgeKind::KotlinImport
                                        | EdgeKind::ElixirImport
                                )
                                || facts
                                    .files
                                    .get(*target)
                                    .is_some_and(|other| same_lang_package(file, other))
                        })
                        .cloned()
                        .collect();
                    push_file_edges(edges, &file.path, &scoped, import_kind, interner);
                }
            }
            for targets in [&file.resolved_imports, &file.named_imports] {
                let targets: std::collections::BTreeSet<_> = targets.iter().cloned().collect();
                push_file_edges(edges, &file.path, &targets, import_kind, interner);
            }
        }
        if ref_kind == EdgeKind::PythonReference {
            if let Some(names) = facts.resolved_references.get(&file.path) {
                let targets: BTreeSet<_> = names.values().flatten().collect();
                push_file_edges(edges, &file.path, targets, ref_kind, interner);
            }
        } else if ref_kind != EdgeKind::PhpUse {
            // Java namespace matches require a subject for this source. Most
            // files in a focused query have none, regardless of the target.
            references.correspondence = correspondence.filter(|symbols| {
                ref_kind != EdgeKind::JavaReference || symbols.subject(&file.path).is_some()
            });
            references.emit(source, edges);
        }
    }
}
include!("reference_targets.rs");

fn emit_go_package_edges(facts: &LangFactMap, edges: &mut Vec<Edge>, interner: &PathInterner) {
    use crate::codebase::lang_frontends::go_packages::{links, PackageLink};
    links(facts, |source, target, link| {
        let kind = match link {
            PackageLink::Tested => EdgeKind::GoImport,
            PackageLink::Used => EdgeKind::GoReference,
        };
        edges.push((
            NodeId::file_in(interner, source),
            NodeId::file_in(interner, target),
            kind,
        ));
    });
}

fn emit_mod_edges(
    facts: &LangFactMap,
    kind: EdgeKind,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for file in facts.files.values() {
        for name in &file.mods {
            let qualified = match file.module.as_deref() {
                Some(parent) => format!("{parent}.{name}"),
                None => name.clone(),
            };
            let targets = facts
                .files_by_module
                .get(&qualified)
                .or_else(|| facts.files_by_module.get(name));
            if let Some(targets) = targets {
                let scoped: std::collections::BTreeSet<_> = targets
                    .iter()
                    .filter(|target| {
                        facts
                            .files
                            .get(*target)
                            .is_some_and(|other| same_lang_package(file, other))
                    })
                    .cloned()
                    .collect();
                push_file_edges(edges, &file.path, &scoped, kind, interner);
            }
        }
    }
}

include!("edge_lang_frontends_packages.rs");

fn push_file_edges<'a>(
    edges: &mut Vec<Edge>,
    source: &Path,
    targets: impl IntoIterator<Item = &'a PathBuf>,
    kind: EdgeKind,
    interner: &PathInterner,
) {
    for target in targets {
        if target != source {
            #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
            if kind == EdgeKind::JavaImport {
                if let Some(observer) = crate::diagnostics::current() {
                    observer.increment("graph.java_import_edges", 1);
                }
            }
            edges.push((
                NodeId::file_in(interner, source),
                NodeId::file_in(interner, target),
                kind,
            ));
        }
    }
}
