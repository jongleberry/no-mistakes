fn emit_lang_edges(
    facts: &LangFactMap,
    import_kind: EdgeKind,
    ref_kind: EdgeKind,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    correspondence: bool,
) {
    if correspondence {
        match ref_kind {
            EdgeKind::KotlinReference => emit_kotlin_function_edges(facts, edges, interner),
            EdgeKind::GoReference | EdgeKind::PhpUse => emit_parsed_subject_edges(facts, ref_kind, edges, interner),
            EdgeKind::JavaReference => emit_java_qualified_subject_edges(facts, edges, interner),
            _ => {}
        }
    }
    for file in facts.files.values() {
        for import in &file.imports {
            if let Some(targets) = facts.files_by_module.get(import) {
                let scoped: std::collections::BTreeSet<_> = targets
                    .iter()
                    .filter(|target| {
                        (correspondence && targets.len() == 1 && matches!(
                            import_kind, EdgeKind::PythonImport | EdgeKind::PhpUse | EdgeKind::RubyRequire
                        )) || matches!(
                            import_kind,
                            EdgeKind::GoImport
                                | EdgeKind::JavaImport
                                | EdgeKind::KotlinImport
                                | EdgeKind::ElixirImport
                                | EdgeKind::DartImport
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
        for reference in &file.references {
            if let Some(targets) = facts.declarations.get(reference) {
                let scoped: std::collections::BTreeSet<_> = targets
                    .iter()
                    .filter(|target| {
                        facts
                            .files
                            .get(*target)
                            .is_some_and(|other| {
                                reference_target_allowed(file, other, reference)
                                    || (correspondence && same_jvm_namespace(file, other, reference, ref_kind))
                            })
                    })
                    .cloned()
                    .collect();
                push_file_edges(edges, &file.path, &scoped, ref_kind, interner);
            }
        }
    }
}

fn same_jvm_namespace(
    file: &LangFileFacts,
    target: &LangFileFacts,
    reference: &str,
    kind: EdgeKind,
) -> bool {
    if !same_lang_package(file, target) {
        return false;
    }
    if kind == EdgeKind::KotlinReference {
        return file.kotlin.as_ref().zip(target.kotlin.as_ref()).is_some_and(|(file, target)| {
            file.namespace == target.namespace
                && !file.imports.contains_key(reference)
                && (file.calls.contains(reference) || file.type_references.contains(reference))
        });
    }
    kind == EdgeKind::JavaReference
        && file.subject.as_ref().is_some_and(|facts| facts.references.contains(reference))
        && !file.imports.iter().any(|import| import.rsplit('.').next() == Some(reference))
        && jvm_namespace(file).is_some_and(|namespace| jvm_namespace(target) == Some(namespace))
}

fn jvm_namespace(file: &LangFileFacts) -> Option<&str> {
    file.module.as_deref().map(|module| module.rsplit_once('.').map_or("", |(ns, _)| ns))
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
    for files in facts.files_by_package.values() {
        let Some(root) = package_root_file(files) else {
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
        let Some(from_root) = package_root_file(from_files) else {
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

fn push_file_edges(
    edges: &mut Vec<Edge>,
    source: &Path,
    targets: &std::collections::BTreeSet<PathBuf>,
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
