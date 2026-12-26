fn emit_parsed_subject_edges(
    facts: &LangFactMap,
    symbols: &crate::codebase::lang_frontends::CorrespondenceFacts,
    kind: EdgeKind,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let mut declarations = std::collections::BTreeMap::new();
    for (file, subject) in files_with_subjects(facts, symbols) {
        let directory = (kind == EdgeKind::GoReference)
            .then(|| file.path.parent())
            .flatten();
        for name in &subject.declarations {
            declarations
                .entry((directory, subject.namespace.as_str(), name.as_str()))
                .or_insert_with(Vec::new)
                .push(&file.path);
        }
    }
    for (file, subject) in files_with_subjects(facts, symbols) {
        let directory = (kind == EdgeKind::GoReference)
            .then(|| file.path.parent())
            .flatten();
        for name in &subject.references {
            let key = (directory, subject.namespace.as_str(), name.as_str());
            let target = declarations
                .get(&key)
                .and_then(|targets| match targets.as_slice() {
                    [target] => Some(*target),
                    many => {
                        let mut local = many.iter().copied().filter(|target| {
                            facts
                                .files
                                .get(*target)
                                .is_some_and(|other| same_lang_package(file, other))
                        });
                        local.next().filter(|_| local.next().is_none())
                    }
                });
            if let Some(target) = target {
                if target != &file.path {
                    edges.push((
                        NodeId::file_in(interner, &file.path),
                        NodeId::file_in(interner, target),
                        kind,
                    ));
                }
            }
        }
    }
}

fn files_with_subjects<'a>(
    facts: &'a LangFactMap,
    symbols: &'a crate::codebase::lang_frontends::CorrespondenceFacts,
) -> impl Iterator<Item = (
    &'a crate::codebase::lang_frontends::LangFileFacts,
    &'a crate::codebase::lang_frontends::SubjectSymbols,
)> {
    facts
        .files
        .values()
        .filter_map(|file| symbols.subject(&file.path).map(|subject| (file, subject)))
}

fn emit_python_source_edges(
    root: &Path,
    facts: &LangFactMap,
    options: &GraphConfigOptions,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for (selected, directories) in &options.python_correspondence_source_directories {
        emit_python_application(root, facts, selected, directories, edges, interner);
    }
}

fn emit_python_application(
    root: &Path,
    facts: &LangFactMap,
    selected: &crate::fx::PathSet,
    directories: &[String],
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    use crate::codebase::lang_frontends::module_from_path;
    let mut aliases = std::collections::BTreeMap::new();
    for (file, package) in facts
        .files
        .values()
        .filter_map(|file| file.package.as_ref().map(|package| (file, package)))
    {
        for directory in directories {
            let package_root = no_mistakes_invocation::RepoPath::resolve_os_path(root, package);
            let source = crate::codebase::ts_resolver::normalize_path(
                &no_mistakes_invocation::RepoPath::resolve_os_path(&package_root, directory),
            );
            if let Some(module) = module_from_path(&source, &file.path) {
                aliases
                    .entry(module)
                    .or_insert_with(std::collections::BTreeSet::new)
                    .insert(&file.path);
            }
        }
    }
    for file in facts
        .files
        .values()
        .filter(|file| selected.contains(&file.path))
    {
        for import in &file.imports {
            if facts.files_by_module.get(import).is_some_and(|targets| {
                targets.iter().any(|target| {
                    facts
                        .files
                        .get(target)
                        .is_some_and(|other| same_lang_package(file, other))
                })
            }) {
                continue;
            }
            let Some(targets) = aliases.get(import) else {
                continue;
            };
            let mut local = targets.iter().copied().filter(|target| {
                facts
                    .files
                    .get(*target)
                    .is_some_and(|other| same_lang_package(file, other))
            });
            let target = match (local.next(), local.next()) {
                (Some(target), None) => Some(target),
                (None, None) if targets.len() == 1 => targets.first().copied(),
                _ => None,
            };
            if let Some(target) = target.filter(|target| *target != &file.path) {
                edges.push((
                    NodeId::file_in(interner, &file.path),
                    NodeId::file_in(interner, target),
                    EdgeKind::PythonImport,
                ));
            }
        }
    }
}

fn emit_java_qualified_subject_edges(
    facts: &LangFactMap,
    symbols: &crate::codebase::lang_frontends::CorrespondenceFacts,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for (file, subject) in files_with_subjects(facts, symbols) {
        for name in subject.references.iter().filter(|name| name.contains('.')) {
            // A nested type or static import owner may live in an enclosing
            // type's file. Prefer the longest known qualified module.
            let mut owners = std::iter::successors(Some(name.as_str()), |owner| {
                owner.rsplit_once('.').map(|(outer, _)| outer)
            })
            .take_while(|owner| owner.contains('.'));
            let Some(targets) = owners.find_map(|owner| facts.files_by_module.get(owner)) else {
                continue;
            };
            let local: std::collections::BTreeSet<_> = targets
                .iter()
                .filter(|target| {
                    facts
                        .files
                        .get(*target)
                        .is_some_and(|other| same_lang_package(file, other))
                })
                .cloned()
                .collect();
            let chosen = if targets.len() == 1 {
                Some(targets)
            } else {
                (local.len() == 1).then_some(&local)
            };
            if let Some(targets) = chosen {
                push_file_edges(
                    edges,
                    &file.path,
                    targets,
                    EdgeKind::JavaReference,
                    interner,
                );
            }
        }
    }
}
