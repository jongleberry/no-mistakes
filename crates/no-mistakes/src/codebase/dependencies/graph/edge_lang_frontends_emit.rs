fn emit_lang_edges(
    facts: &LangFactMap,
    import_kind: EdgeKind,
    ref_kind: EdgeKind,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    correspondence: Option<&crate::codebase::lang_frontends::CorrespondenceFacts>,
) {
    if ref_kind == EdgeKind::DartReference { return emit_dart_edges(facts, edges, interner); }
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
        correspondence,
    };
    for (source, file) in facts.files.values().enumerate() {
        let imports = if import_kind == EdgeKind::PhpUse { &file.path_modules } else { &file.imports };
        for import in imports {
            let modules = imported_modules(facts, file, import, import_kind).into_iter();
            for targets in modules.filter_map(|module| facts.files_by_module.get(module)) {
                let scoped: std::collections::BTreeSet<_> = targets
                    .iter()
                    .filter(|target| {
                        if import_kind == EdgeKind::PythonImport && targets.len() > 1
                            && targets.contains(&target.with_extension("").join("__init__.py")) {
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
        if ref_kind == EdgeKind::PythonReference {
            if let Some(names) = facts.resolved_references.get(&file.path) {
                let targets: BTreeSet<_> = names.values().flatten().collect();
                push_file_edges(edges, &file.path, targets, ref_kind, interner);
            }
        } else if ref_kind != EdgeKind::PhpUse {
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
        edges.push((NodeId::file_in(interner, source), NodeId::file_in(interner, target), kind));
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

fn emit_package_edges(
    facts: &LangFactMap,
    kind: EdgeKind,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for (pkg, files) in &facts.files_by_package {
        let Some(root) = facts
            .package_roots
            .get(pkg)
            .map(PathBuf::as_path)
            .or_else(|| package_root_file(files))
        else {
            continue;
        };
        push_file_edges(edges, root, files, kind, interner);
    }
}

fn emit_path_dep_package_edges(
    facts: &LangFactMap,
    kind: EdgeKind,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for (from_pkg, to_pkg) in &facts.package_path_deps {
        let Some(from_files) = facts.files_by_package.get(from_pkg) else {
            continue;
        };
        let Some(from_root) = facts
            .package_roots
            .get(from_pkg)
            .map(PathBuf::as_path)
            .or_else(|| package_root_file(from_files))
        else {
            continue;
        };
        let Some(to_files) = facts.files_by_package.get(to_pkg) else {
            continue;
        };
        push_file_edges(edges, from_root, to_files, kind, interner);
    }
}

fn package_root_file(files: &std::collections::BTreeSet<PathBuf>) -> Option<&Path> {
    let named = |want: &str| {
        files
            .iter()
            .find(|path| path.file_name().and_then(|name| name.to_str()) == Some(want))
    };
    named("lib.rs")
        .or_else(|| named("main.rs"))
        .or_else(|| named("composer.json"))
        .or_else(|| named("mod.rs"))
        .or_else(|| files.iter().next())
        .map(PathBuf::as_path)
}

fn push_file_edges<'a>(
    edges: &mut Vec<Edge>,
    source: &Path,
    targets: impl IntoIterator<Item = &'a PathBuf>,
    kind: EdgeKind,
    interner: &PathInterner,
) {
    for target in targets {
        if target != source {
            edges.push((
                NodeId::file_in(interner, source),
                NodeId::file_in(interner, target),
                kind,
            ));
        }
    }
}
