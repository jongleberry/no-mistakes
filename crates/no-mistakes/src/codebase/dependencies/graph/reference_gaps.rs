/// A name in another package that can be neither linked nor ruled out: a method
/// on a value whose type is not written, or one whose `impl` is for a type that
/// the file names and does not import from that package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameGap {
    pub source: PathBuf,
    pub target: PathBuf,
    pub name: String,
}

impl NameGap {
    pub fn detail(&self) -> String {
        format!(
            "`{}` may be the one that {} declares. The type it is called on cannot be \
             read, so no dependency edge is drawn",
            self.name,
            self.target.display()
        )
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
    let reach = closure_of(facts, file);
    if reach.is_none() || !crate_bound(kind, facts, file) {
        return Vec::new();
    }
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
            let bound = crate_bound(kind, facts, other);
            if name_match(bound, reach, file, other) != NameMatch::Reached {
                continue;
            }
            if written.links(facts, file, other, &imports, reference) {
                linked.insert(target);
            } else if undecided(facts, file, other, &imports, &written, reference) {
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

/// Whether `name` in `file` is one that may or may not be the one `target` declares.
fn rust_name_is_open(
    kind: EdgeKind,
    facts: &LangFactMap,
    file: &LangFileFacts,
    target: &LangFileFacts,
    name: &str,
) -> bool {
    let reach = closure_of(facts, file);
    let bound = crate_bound(kind, facts, file) && crate_bound(kind, facts, target);
    reach.is_some()
        && name_match(bound, reach, file, target) == NameMatch::Reached
        && undecided(
            facts,
            file,
            target,
            &ReferenceImports::for_kind(kind, file, facts),
            &Written::new(facts, file),
            name,
        )
}

/// A match by module name alone would have linked these, and nothing rules it out.
fn undecided(
    facts: &LangFactMap,
    file: &LangFileFacts,
    target: &LangFileFacts,
    imports: &ReferenceImports<'_>,
    written: &Written<'_>,
    reference: &str,
) -> bool {
    let Some(module) = target.module.as_deref() else {
        return false;
    };
    let candidate = file.module.as_deref() == Some(module)
        || imports.reaches(module, reference, false)
        || module_below(&written.reached, target);
    if !candidate {
        return false;
    }
    let called = |facts: &LangFactMap| {
        facts
            .rust_members
            .get(&file.path)
            .is_some_and(|members| members.method_calls.contains(reference))
    };
    // A type that this package declares is not the one in the other package.
    let foreign_owner = |owner: &str| {
        !file.declarations.iter().any(|item| item == owner)
            && !declares_in(facts, file, &file.package, owner)
    };
    called(facts) || named_owners(facts, file, target, reference).any(foreign_owner)
}
