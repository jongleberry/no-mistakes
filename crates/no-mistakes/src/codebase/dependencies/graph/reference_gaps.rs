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

impl ReferenceFacts<'_> {
    /// Rust files whose use of a name in `declaration` cannot be ruled out. The
    /// symbol queries keep them, so an export in use is not reported dead.
    fn undecided(&self, declaration: &Path) -> Vec<PathBuf> {
        let Self::Lang(facts, _, EdgeKind::RustUse) = self else {
            return Vec::new();
        };
        let gaps = rust_name_gaps(facts).into_iter();
        let gaps = gaps.filter(|gap| gap.target == declaration);
        gaps.map(|gap| gap.source).collect()
    }
}

/// Every undecided pair of files, with the first name that leaves it open.
pub(crate) fn rust_name_gaps(facts: &LangFactMap) -> Vec<NameGap> {
    let kind = EdgeKind::RustUse;
    facts
        .files
        .values()
        .collect::<Vec<_>>()
        .par_iter()
        .flat_map_iter(|file| file_name_gaps(kind, facts, file))
        .collect()
}

fn file_name_gaps(kind: EdgeKind, facts: &LangFactMap, file: &LangFileFacts) -> Vec<NameGap> {
    let Some(packages) = compiling_packages(kind, facts, file, &[]) else {
        return Vec::new();
    };
    let imports = ReferenceImports::for_kind(kind, file, facts);
    let written = Written::new(facts, file);
    let mut linked: BTreeSet<&Path> = file
        .resolved_imports
        .iter()
        .chain(&file.named_imports)
        .map(PathBuf::as_path)
        .collect();
    let mut open: BTreeMap<&Path, &str> = BTreeMap::new();
    for reference in &file.references {
        for target in facts.declarations.get(reference).into_iter().flatten() {
            let Some(other) = facts.files.get(target) else {
                continue;
            };
            if !reaches_package(kind, facts, &packages, other) {
                continue;
            }
            if written.links(facts, file, other, &imports, reference) {
                linked.insert(target);
            } else if undecided(facts, file, other, &imports, reference) {
                open.entry(target).or_insert(reference);
            }
        }
    }
    open.into_iter()
        .filter(|(target, _)| !linked.contains(target))
        .map(|(target, name)| NameGap {
            source: file.path.clone(),
            target: target.to_path_buf(),
            name: name.to_string(),
        })
        .collect()
}

/// `other` is in another package, one that `packages` can use.
fn reaches_package(
    kind: EdgeKind,
    facts: &LangFactMap,
    packages: &[&str],
    other: &LangFileFacts,
) -> bool {
    let target = compiling_packages(kind, facts, other, &[]);
    name_match(facts, Some(packages), target.as_deref()) == NameMatch::Reached
}

/// Whether `name` in `file` is one that may or may not be the one `target` declares.
fn rust_name_is_open(
    kind: EdgeKind,
    facts: &LangFactMap,
    file: &LangFileFacts,
    target: &LangFileFacts,
    name: &str,
) -> bool {
    compiling_packages(kind, facts, file, &[])
        .is_some_and(|packages| reaches_package(kind, facts, &packages, target))
        && undecided(
            facts,
            file,
            target,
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
fn undecided(
    facts: &LangFactMap,
    file: &LangFileFacts,
    target: &LangFileFacts,
    imports: &ReferenceImports<'_>,
    reference: &str,
) -> bool {
    let Some(module) = target.module.as_deref() else {
        return false;
    };
    if file.module.as_deref() != Some(module) && !imports.reaches(module, reference, false) {
        return false;
    }
    let source = facts.rust_members.get(&file.path);
    let in_path = source.is_some_and(|members| members.dependency_names.contains(reference));
    if in_path && !declared_across(facts, file, reference) {
        return true;
    }
    // Only a member of an `impl` can be called on a value or through a type.
    let is_member = facts.rust_members.get(&target.path).is_some_and(|members| {
        members.impl_members.iter().any(|(member, _)| member == reference)
    });
    // A type that this package declares is not the one in the other package.
    let foreign_owner = |owner: &str| {
        !file.declarations.iter().any(|item| item == owner)
            && !declares_in(facts, file, &file.package, owner)
    };
    is_member
        && (source.is_some_and(|members| members.method_calls.contains(reference))
            || named_owners(facts, file, target, reference).any(foreign_owner))
}
