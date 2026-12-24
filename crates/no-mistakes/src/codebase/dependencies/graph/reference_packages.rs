// Which packages a referenced name is judged by.
/// How a referenced name can lead from one file to another.
#[derive(PartialEq)]
enum NameMatch {
    /// By module, and by a name found anywhere in the imports.
    Open,
    /// By module only: the same Rust package, or one in its closure.
    Module,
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
            found = NameMatch::Module;
        }
    }
    found
}

fn reference_target_allowed(
    kind: EdgeKind,
    facts: &LangFactMap,
    file: &LangFileFacts,
    target: &LangFileFacts,
    reference: &str,
    unread: &[rust_test_facts::UnreadInclude],
) -> bool {
    let imports = ReferenceImports::for_kind(kind, file, facts);
    let source_packages = compiling_packages(kind, facts, file, unread);
    let target_packages = compiling_packages(kind, facts, target, unread);
    // Written paths, followed through declared dependencies, count everywhere.
    let written = || {
        file.resolved_imports.contains(&target.path) || file.named_imports.contains(&target.path)
    };
    match name_match(facts, source_packages.as_deref(), target_packages.as_deref()) {
        NameMatch::Open => imports.allows(file, target, reference, true),
        NameMatch::Module => written() || imports.allows(file, target, reference, false),
        NameMatch::Never => written(),
    }
}

impl ReferenceFacts<'_> {
    /// The code that could still make `name` used, because it compiles a file
    /// that cannot be told: the declaration, or a file with that name.
    pub(crate) fn possible_uses(
        &self,
        declaration: &Path,
        name: &str,
    ) -> Vec<&rust_test_facts::UnreadInclude> {
        let Self::Lang(facts, _, kind) = self else {
            return Vec::new();
        };
        let Some(target) = facts.files.get(declaration) else {
            return Vec::new();
        };
        if !target.declarations.iter().any(|item| item == name) {
            return Vec::new();
        }
        let named = |file: &&LangFileFacts| {
            file.path != declaration && file.references.iter().any(|item| item == name)
        };
        let users: Vec<_> = facts.files.values().filter(named).collect();
        let used = |unread: &[rust_test_facts::UnreadInclude]| {
            let mut users = users.iter();
            users.any(|file| reference_target_allowed(*kind, facts, file, target, name, unread))
        };
        let unread = &facts.unread_includes;
        if unread.is_empty() || !used(unread) {
            return Vec::new();
        }
        let alone = |one: &&rust_test_facts::UnreadInclude| used(std::slice::from_ref(*one));
        let found: Vec<_> = unread.iter().filter(alone).collect();
        // Two of them can be needed: for the declaration and for the user.
        if found.is_empty() {
            return unread.iter().collect();
        }
        found
    }
}
