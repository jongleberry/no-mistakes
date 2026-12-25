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
    let declarers = Declarers::new(facts, EdgeKind::RustUse);
    facts
        .files
        .values()
        .collect::<Vec<_>>()
        .par_iter()
        .flat_map_iter(|file| file_name_gaps(facts, &declarers, file))
        .collect()
}

fn file_name_gaps(
    facts: &LangFactMap,
    declarers: &Declarers<'_>,
    file: &LangFileFacts,
) -> Vec<NameGap> {
    let kind = EdgeKind::RustUse;
    let Some(packages) = compiling_packages(kind, facts, file, &[]) else {
        return Vec::new();
    };
    let imports = ReferenceImports::for_kind(kind, file, facts);
    let written = Written::new(facts, file);
    let mut open: BTreeMap<usize, &str> = BTreeMap::new();
    for reference in &file.references {
        for (id, other) in declarers.of(reference) {
            // The module test in `undecided` is the cheapest, and rules out most.
            if !open.contains_key(&id)
                && undecided(&written, other.file, other.members, &imports, reference)
                && reaches_package(facts, &packages, other.packages.as_deref())
            {
                open.insert(id, reference);
            }
        }
    }
    open.into_iter()
        .map(|(id, name)| (&declarers.files[id], name))
        // A pair that any name links is not open.
        .filter(|(other, _)| {
            let target = &other.file.path;
            !file.resolved_imports.contains(target)
                && !file.named_imports.contains(target)
                && !other.file.declarations.iter().any(|item| {
                    written.names().contains(item.as_str())
                        && written.links(other.file, other.members, &imports, item)
                })
        })
        .map(|(other, name)| NameGap {
            source: file.path.clone(),
            target: other.file.path.clone(),
            name: name.to_string(),
        })
        .collect()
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
    let in_path = source.is_some_and(|members| members.dependency_names.contains(reference));
    if in_path && !declared_across(facts, file, reference) {
        return true;
    }
    // Only a member of an `impl` can be called on a value or through a type.
    let is_member = members.is_some_and(|members| members.impl_members.contains_key(reference));
    // A type that this package declares is not the one in the other package.
    let foreign_owner = |owner: Owner<'_>| {
        !declares(facts, file, owner.name)
            && !declares_in(facts, file, &file.package, owner.name)
    };
    is_member
        && (source.is_some_and(|members| members.method_calls.contains(reference))
            || written.named_owners(members, reference).any(foreign_owner))
}
