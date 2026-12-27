/// A name in another package that can be neither linked nor ruled out: a method
/// on a value whose type is not written, one whose `impl` is for a type that the
/// file names and does not import from that package, or a name on a path into a
/// dependency that leads to no file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameGap {
    pub source: PathBuf,
    pub target: PathBuf,
    pub name: String,
}

impl NameGap {
    pub fn detail(&self) -> String {
        format!(
            "`{}` may be the one that {} declares. What it is written on does not lead \
             to a file, so no dependency edge is drawn",
            self.name,
            self.target.display()
        )
    }
}

/// By declaring file, the Rust files whose use of a name in it cannot be ruled
/// out. The symbol queries keep them, so an export in use is not reported dead.
pub(crate) type UndecidedSources = BTreeMap<PathBuf, Vec<PathBuf>>;

impl ReferenceFacts<'_> {
    /// A pass over the whole repository, so a query runs it once.
    pub(crate) fn undecided_sources(&self) -> UndecidedSources {
        let mut sources = UndecidedSources::new();
        if let Self::Lang(facts, _, EdgeKind::RustUse) = self {
            for gap in rust_name_gaps(facts) {
                sources.entry(gap.target).or_default().push(gap.source);
            }
        }
        sources
    }
}

/// Every undecided pair of files, with the first name that leaves it open.
pub(crate) fn rust_name_gaps(facts: &LangFactMap) -> Vec<NameGap> {
    let index = GapIndex::new(facts, EdgeKind::RustUse);
    let each = |(id, source)| file_name_gaps(facts, &index, id, source);
    let mut gaps: Vec<_> = index.files.par_iter().enumerate().flat_map_iter(each).collect();
    for (file, members) in &facts.rust_members {
        gaps.extend(members.uncertain_items.iter().map(|(target, name)| NameGap {
            source: file.clone(), target: target.clone(), name: name.clone(),
        }));
    }
    gaps
}

fn file_name_gaps(
    facts: &LangFactMap, index: &GapIndex<'_>, source_id: usize, source: &Declarer<'_>,
) -> Vec<NameGap> {
    let Some(packages) = source.packages.as_deref() else { return Vec::new() };
    let file = source.file;
    let imports = ReferenceImports::for_kind(EdgeKind::RustUse, file, facts);
    let mut candidates = index.candidates(file, &imports);
    candidates.retain(|&id| {
        let other = &index.files[id];
        id != source_id
            && !file.resolved_imports.contains(&other.file.path)
            && !file.named_imports.contains(&other.file.path)
            && reaches_package(facts, packages, other.packages.as_deref())
    });
    if candidates.is_empty() { return Vec::new(); }
    let written = Written::new(facts, file);
    let mut gaps = Vec::new();
    for id in candidates {
        let other = &index.files[id];
        let mut first: Option<&str> = None;
        let mut linked = false;
        for name in other.file.declarations.iter().map(String::as_str).filter(|n| written.has_name(n)) {
            if written.links(other.file, other.members, &imports, name) {
                linked = true;
                break;
            }
            if first.is_none_or(|prev| name < prev)
                && undecided(&written, other.file, other.members, &imports, name)
            {
                first = Some(name);
            }
        }
        if let Some(name) = (!linked).then_some(first).flatten() {
            gaps.push(NameGap { source: file.path.clone(), target: other.file.path.clone(), name: name.to_string() });
        }
    }
    gaps
}

/// Whether `name` in `file` is one that may or may not be the one `target` declares.
fn rust_name_is_open(
    kind: EdgeKind,
    facts: &LangFactMap,
    file: &LangFileFacts,
    target: &LangFileFacts,
    name: &str,
) -> bool {
    compiling_packages(kind, facts, file, &[]).is_some_and(|packages| {
        let other = compiling_packages(kind, facts, target, &[]);
        reaches_package(facts, &packages, other.as_deref())
    }) && undecided(
        &Written::new(facts, file),
        target,
        facts.rust_members.get(&target.path),
        &ReferenceImports::for_kind(kind, file, facts),
        name,
    )
}

/// A path that `file` writes into another package does lead to a file that
/// declares `name`, so the name is not one that leads nowhere.
fn declared_across(facts: &LangFactMap, file: &LangFileFacts, name: &str) -> bool {
    file.resolved_imports
        .iter()
        .chain(&file.named_imports)
        .filter_map(|path| facts.files.get(path))
        .any(|other| other.package != file.package && other.declarations.iter().any(|d| d == name))
}

/// `file` re-exports `name` via `pub use` and does not declare it itself.
fn reexports_only(file: &LangFileFacts, name: &str) -> bool {
    let mut seen = false;
    for (item, kind) in file.declarations.iter().zip(&file.declaration_kinds) {
        if item == name {
            if *kind != "re-export" {
                return false;
            }
            seen = true;
        }
    }
    seen
}

/// `file` takes `name` from a module of its own package which, directly or
/// through others, takes it from a dependency on a path that leads to no file.
fn relayed(facts: &LangFactMap, file: &LangFileFacts, name: &str) -> bool {
    let mut seen = crate::fx::fx_set();
    seen.insert(&file.path);
    let mut queue = vec![file];
    while let Some(next) = queue.pop() {
        if !facts.rust_members.get(&next.path).is_some_and(|m| m.has_local_name(name)) {
            continue;
        }
        let imports = next.resolved_imports.iter().chain(&next.named_imports);
        for other in imports.filter_map(|path| facts.files.get(path)) {
            if other.package != file.package || !seen.insert(&other.path) || !reexports_only(other, name) {
                continue;
            }
            if facts.rust_members.get(&other.path).is_some_and(|m| m.has_dependency_name(name))
                && !declared_across(facts, other, name)
            {
                return true;
            }
            queue.push(other);
        }
    }
    false
}

/// A match by module name alone would have linked these, and nothing rules it out.
fn undecided<'a>(
    written: &Written<'a>,
    target: &LangFileFacts,
    members: Option<&'a RustMembers>,
    imports: &ReferenceImports<'_>,
    reference: &str,
) -> bool {
    let (facts, file) = (written.facts, written.file);
    let Some(module) = target.module.as_deref() else {
        return false;
    };
    if file.module.as_deref() != Some(module) && !imports.reaches(module, reference, false) {
        return false;
    }
    let source = written.source();
    let in_path = source.is_some_and(|members| members.has_dependency_name(reference));
    if (in_path && !declared_across(facts, file, reference)) || relayed(facts, file, reference) {
        return true;
    }
    // Only a member of an `impl` can be called on a value or through a type.
    let is_member = members.is_some_and(|members| members.has_impl_member(reference));
    // A type that this package declares is not the one in the other package,
    // unless it only arrives through a re-export from an unlisted dependency.
    let own_reexport = |owner: &str| {
        reexports_only(file, owner)
            && ((source.is_some_and(|m| m.has_dependency_name(owner))
                && !declared_across(facts, file, owner))
                || relayed(facts, file, owner))
    };
    let foreign_owner = |owner: &str| {
        (!declares(facts, file, owner) || own_reexport(owner))
            && (!declares_in(facts, file, &file.package, owner) || relayed(facts, file, owner))
    };
    is_member
        && (source.is_some_and(|members| members.method_calls.contains(reference))
            || written.named_owners(members, reference).any(foreign_owner))
}
