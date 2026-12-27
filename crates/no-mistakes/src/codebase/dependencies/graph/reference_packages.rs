// Which packages a referenced name is judged by.
/// How a referenced name can lead from one file to another.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NameMatch {
    /// By module, and by a name found anywhere in the imports.
    Open,
    /// By module only, inside the same Rust package.
    Module,
    /// Along something the file writes that leads into another package.
    Reached,
    /// Never: no package that compiles the source can use the target.
    Never,
}

/// The packages that compile a Rust file: its own, and each one that borrows it.
/// `None` when that cannot be told, so a name is not judged by its package.
/// `unread` adds those with an include that could take the file.
fn compiling_packages<'a>(
    kind: EdgeKind,
    facts: &'a LangFactMap,
    file: &'a LangFileFacts,
    unread: &'a [rust_test_facts::UnreadInclude],
) -> Option<Vec<&'a str>> {
    if kind != EdgeKind::RustUse || facts.unbound_files.contains(&file.path) {
        return None;
    }
    let mut packages: Vec<_> = file.package.as_deref().into_iter().collect();
    let borrowers = facts.compiled_by.get(&file.path).into_iter().flatten();
    packages.extend(borrowers.map(|(name, _)| name.as_str()));
    for include in unread {
        if include.can_take(&file.path) {
            packages.push(include.package_name.as_deref()?);
        }
    }
    Some(packages)
}

fn name_match(
    facts: &LangFactMap,
    source: Option<&[&str]>,
    target: Option<&[&str]>,
) -> NameMatch {
    let (Some(source), Some(target)) = (source, target) else {
        return NameMatch::Open;
    };
    if source.iter().any(|package| target.contains(package)) {
        return NameMatch::Module;
    }
    let mut found = NameMatch::Never;
    for package in source {
        let Some(reach) = facts.crate_reach.get(*package) else {
            return NameMatch::Open;
        };
        if target.iter().any(|package| reach.contains(*package)) {
            found = NameMatch::Reached;
        }
    }
    found
}

pub(super) fn receiver_can_reach(facts: &LangFactMap, source: &Path, target: &Path) -> bool {
    let packages = |path: &Path| {
        compiling_packages(EdgeKind::RustUse, facts, facts.files.get(path)?, &facts.unread_includes)
    };
    name_match(facts, packages(source).as_deref(), packages(target).as_deref()) != NameMatch::Never
}

// Autoloaded references use the path selected in the source's lexical scope.
// Preserve explicit qualified declarations outside the autoload convention.
fn resolved_target(
    kind: EdgeKind,
    facts: &LangFactMap,
    file: &LangFileFacts,
    target: &LangFileFacts,
    reference: &str,
) -> Option<bool> {
    // A test can reopen an app namespace. Its declaration does not
    // provide that namespace to application code. Explicit requires
    // are separate edges.
    if kind == EdgeKind::RubyReference
        && file.module.as_deref().is_some_and(|key| key.starts_with("app/"))
        && target.module.as_deref().is_some_and(|key| {
            key.starts_with("spec/") || key.starts_with("test/")
        })
    {
        return Some(false);
    }
    let rails = kind == EdgeKind::RubyReference
        && target.module.as_deref().is_some_and(|key| key.starts_with("app/"));
    if rails || matches!(kind, EdgeKind::DartReference | EdgeKind::PythonReference) {
        let paths = facts.resolved_references.get(&file.path)
            .and_then(|names| names.get(reference));
        if rails && paths.is_none() && reference.contains("::")
            && target.declarations.iter().any(|name| name == reference)
        {
            return None;
        }
        return Some(paths.is_some_and(|paths| paths.contains(&target.path)));
    }
    None
}

fn reference_target_allowed(
    kind: EdgeKind,
    facts: &LangFactMap,
    file: &LangFileFacts,
    target: &LangFileFacts,
    reference: &str,
    (unread, target_unread): (&[rust_test_facts::UnreadInclude], &[rust_test_facts::UnreadInclude]),
) -> bool {
    if let Some(allowed) = resolved_target(kind, facts, file, target, reference) {
        return allowed;
    }
    let imports = ReferenceImports::for_kind(kind, file, facts);
    let source_packages = compiling_packages(kind, facts, file, unread);
    let target_packages = compiling_packages(kind, facts, target, target_unread);
    // Written paths, followed through declared dependencies, count everywhere.
    let written = || {
        file.resolved_imports.contains(&target.path) || file.named_imports.contains(&target.path)
    };
    let lost = || {
        let mut lost = unread.iter().filter(|one| one.file == file.path);
        lost.any(|one| lost_name_can_be(facts, one, reference, target_packages.as_deref()))
    };
    match name_match(facts, source_packages.as_deref(), target_packages.as_deref()) {
        NameMatch::Open => imports.allows(file, target, reference, true),
        NameMatch::Module => {
            written() || imports.allows(file, target, reference, false) || lost()
        }
        NameMatch::Reached => {
            written()
                || lost()
                || Written::new(facts, file).links(
                    target,
                    facts.rust_members.get(&target.path),
                    &imports,
                    reference,
                )
        }
        NameMatch::Never => written(),
    }
}

/// Whether the package of `lost` can use the packages that compile a declaration
/// of `name`, one of the names that could not be followed.
fn lost_name_can_be(
    facts: &LangFactMap,
    lost: &rust_test_facts::UnreadInclude,
    name: &str,
    target: Option<&[&str]>,
) -> bool {
    let package = lost.package_name.as_deref();
    lost.names.contains(name)
        && name_match(facts, package.as_slice().into(), target) != NameMatch::Never
}

/// The lost names that hide a link: a listed file declares one where that
/// package can use it, and nothing else links the two files. A module is linked
/// by its path, so it hides none.
pub(crate) fn declared_lost_names(
    facts: &LangFactMap,
    lost: &rust_test_facts::UnreadInclude,
) -> BTreeSet<String> {
    let Some(user) = facts.files.get(&lost.file) else {
        return BTreeSet::new();
    };
    let item = |target: &LangFileFacts, name: &String| {
        let mut declared = target.declarations.iter().zip(&target.declaration_kinds);
        declared.any(|(declared, kind)| declared == name && *kind != "module")
    };
    let hides = |name: &String| {
        let files = facts.declarations.get(name).into_iter().flatten();
        let mut files = files.filter_map(|path| facts.files.get(path));
        files.any(|target| {
            let packages = compiling_packages(EdgeKind::RustUse, facts, target, &[]);
            target.path != lost.file
                && item(target, name)
                && lost_name_can_be(facts, lost, name, packages.as_deref())
                && !reference_target_allowed(EdgeKind::RustUse, facts, user, target, name, (&[], &[]))
        })
    };
    let hiding = lost.names.iter();
    let hiding = hiding.filter(|name| user.references.contains(name) && hides(name));
    hiding.cloned().collect()
}

// Dart resolves both written URIs and visible names to files in the frontend.
// The import strings retained for symbol reports are not unique across packages.
fn emit_dart_edges(facts: &LangFactMap, edges: &mut Vec<Edge>, interner: &PathInterner) {
    for file in facts.files.values() {
        push_file_edges(edges, &file.path, &file.resolved_imports, EdgeKind::DartImport, interner);
    }
    for (path, names) in &facts.resolved_references {
        let targets: BTreeSet<_> = names.values().flatten().collect();
        push_file_edges(edges, path, targets, EdgeKind::DartReference, interner);
    }
}
