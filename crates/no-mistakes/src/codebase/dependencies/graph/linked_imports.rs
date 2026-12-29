//! Resolve only names present in the parsed imports. The target must belong
//! to this frontend's file set, including its package and build filters.
use super::{push_file_edges, Edge, EdgeKind, LangFactMap, LinkedInputs, PathInterner};
use crate::codebase::lang_frontends::CollectedLangFacts;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

pub(super) fn emit(
    links: &LinkedInputs,
    facts: &CollectedLangFacts,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for (language, kind) in [
        (&facts.python, EdgeKind::PythonImport),
        (&facts.ruby, EdgeKind::RubyRequire),
        (&facts.dart, EdgeKind::DartImport),
        (&facts.elixir, EdgeKind::ElixirImport),
    ] {
        for file in language.files.values() {
            let mut probe = |path: &Path| {
                let Some(target) = links.project(path) else {
                    return;
                };
                if language.files.contains_key(&target) {
                    push_file_edges(edges, &file.path, [&target], kind, interner);
                }
            };
            if let Some(loads) = language.unresolved_loads.get(&file.path) {
                for path in loads {
                    probe(path);
                }
            }
            if let Some(package) = &file.package {
                // A patch can name an attribute below the module. Probe dotted
                // prefixes only for visible string targets with no ordinary match.
                for target in language
                    .unresolved_modules
                    .get(&file.path)
                    .into_iter()
                    .flatten()
                {
                    probe_python(language, package, target, true, &mut probe);
                }
                for name in &file.imports {
                    probe_import(links, language, kind, package, name, &mut probe);
                }
            }
        }
    }
    go(links, &facts.go, edges, interner);
}

fn probe_import(
    links: &LinkedInputs,
    facts: &LangFactMap,
    kind: EdgeKind,
    package: &str,
    name: &str,
    probe: &mut impl FnMut(&Path),
) {
    let package_path = || {
        crate::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
            &links.root,
            package,
        ))
    };
    match kind {
        EdgeKind::PythonImport => probe_python(facts, package, name, false, probe),
        EdgeKind::RubyRequire => probe(&package_path().join(name).with_extension("rb")),
        EdgeKind::DartImport => {
            if let Some((owner, path)) = name
                .strip_prefix("package:")
                .and_then(|uri| uri.split_once('/'))
            {
                for root in facts.import_roots.get(owner).into_iter().flatten() {
                    probe(&RepoPath::resolve_os_path(root, path));
                }
            } else {
                probe(&package_path().join(name));
            }
        }
        _ => {}
    }
}

// Walk the lexical parents once. Each can run a package initializer,
// even when a nested link puts the child in a different directory.
fn probe_python(
    facts: &LangFactMap,
    package: &str,
    name: &str,
    string_target: bool,
    probe: &mut impl FnMut(&Path),
) {
    let module = name.replace('.', "/");
    for root in facts.import_roots.get(package).into_iter().flatten() {
        let mut prefix = Some(module.as_str());
        while let Some(part) = prefix {
            let base = RepoPath::resolve_os_path(root, part);
            if string_target || part == module {
                probe(&base.with_extension("py"));
            }
            probe(&base.join("__init__.py"));
            prefix = part.rsplit_once('/').map(|(parent, _)| parent);
        }
    }
}

// A Go import names a directory, so index the prepared package members by folder.
fn go(links: &LinkedInputs, facts: &LangFactMap, edges: &mut Vec<Edge>, interner: &PathInterner) {
    let mut members: crate::fx::FxHashMap<&Path, Vec<&PathBuf>> = Default::default();
    for path in facts.files.keys() {
        if let Some(dir) = path.parent() {
            members.entry(dir).or_default().push(path);
        }
    }
    if members.is_empty() {
        return;
    }
    for file in facts.files.values() {
        for import in &file.imports {
            let mut probe = |dir: &Path| {
                let Some(target) = links.project(dir) else {
                    return;
                };
                if let Some(paths) = members.get(target.as_path()) {
                    push_file_edges(
                        edges,
                        &file.path,
                        paths.iter().copied(),
                        EdgeKind::GoImport,
                        interner,
                    );
                }
            };
            go_directories(facts, import, &mut probe);
        }
    }
}

fn go_directories(facts: &LangFactMap, import: &str, probe: &mut impl FnMut(&Path)) {
    // Use the longest configured module prefix. Without a manifest Go's
    // existing resolver matches folder suffixes instead.
    for (i, _) in import.rmatch_indices('/') {
        if let Some(roots) = facts.import_roots.get(&import[..i]) {
            for root in roots {
                probe(&RepoPath::resolve_os_path(root, &import[i + 1..]));
            }
            return;
        }
    }
    for root in facts.import_roots.get("").into_iter().flatten() {
        probe(&RepoPath::resolve_os_path(root, import));
        for (i, _) in import.match_indices('/') {
            probe(&RepoPath::resolve_os_path(root, &import[i + 1..]));
        }
    }
}
