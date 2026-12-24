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
    let lost = || {
        let mut lost = unread.iter().filter(|one| one.file == file.path);
        lost.any(|one| lost_name_can_be(facts, one, reference, target_packages.as_deref()))
    };
    match name_match(facts, source_packages.as_deref(), target_packages.as_deref()) {
        NameMatch::Open => imports.allows(file, target, reference, true),
        NameMatch::Module => {
            written() || imports.allows(file, target, reference, false) || lost()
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

/// Whether `file` could reach a declaration of `target` once `include` takes it.
/// Where the file ends up is not known then, so neither is what its names mean:
/// a re-export, a glob or the code around an `include!` can bring each one in.
fn unread_use_can_be(
    facts: &LangFactMap,
    include: &rust_test_facts::UnreadInclude,
    file: &LangFileFacts,
    target: Option<&[&str]>,
) -> bool {
    let package = include.package_name.as_deref();
    // Any file in any package: that says nothing about this one.
    let anything = package.is_none() && include.ends_with.is_none();
    include.names.is_empty()
        && !anything
        && include.can_take(&file.path)
        && name_match(facts, package.as_ref().map(std::slice::from_ref), target) != NameMatch::Never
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
                && !reference_target_allowed(EdgeKind::RustUse, facts, user, target, name, &[])
        })
    };
    let hiding = lost.names.iter();
    let hiding = hiding.filter(|name| user.references.contains(name) && hides(name));
    hiding.cloned().collect()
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
            let packages = compiling_packages(*kind, facts, target, unread);
            users.iter().any(|file| {
                let mut unread_uses = unread.iter();
                reference_target_allowed(*kind, facts, file, target, name, unread)
                    || unread_uses
                        .any(|one| unread_use_can_be(facts, one, file, packages.as_deref()))
            })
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
