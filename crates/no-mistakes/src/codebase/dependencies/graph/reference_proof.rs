/// What one file writes, for judging names in another package. Each part is read
/// once, when the first name asks for it.
struct Written<'a> {
    facts: &'a LangFactMap,
    file: &'a LangFileFacts,
    reached: std::cell::OnceCell<Vec<(&'a str, &'a str)>>,
    pins: std::cell::OnceCell<Vec<(&'a str, &'a str, Option<&'a str>)>>,
    renamed: std::cell::OnceCell<Renamed<'a>>,
    source: std::cell::OnceCell<Option<&'a RustMembers>>,
}

/// For each name that an imported file renames, the new word, where this file
/// writes it, and the file that renames it.
type Renamed<'a> = crate::fx::FxHashMap<&'a str, Vec<(&'a str, &'a LangFileFacts)>>;

impl<'a> Written<'a> {
    fn new(facts: &'a LangFactMap, file: &'a LangFileFacts) -> Self {
        Self {
            facts,
            file,
            reached: Default::default(),
            pins: Default::default(),
            renamed: Default::default(),
            source: Default::default(),
        }
    }

    fn source(&self) -> Option<&'a RustMembers> {
        let read = || self.facts.rust_members.get(&self.file.path);
        *self.source.get_or_init(read)
    }

    fn has_name(&self, name: &str) -> bool {
        self.file
            .references
            .binary_search_by(|item| item.as_str().cmp(name))
            .is_ok()
    }

    fn pins(&self) -> &[(&'a str, &'a str, Option<&'a str>)] {
        self.pins.get_or_init(|| module_pins(self.facts, self.file))
    }

    /// A name in another package links only along what the file writes. Its own
    /// module name is not written, so it counts for nothing here.
    fn links(
        &self,
        target: &LangFileFacts,
        members: Option<&'a RustMembers>,
        imports: &ReferenceImports<'_>,
        reference: &str,
    ) -> bool {
        let reached = || {
            self.reached
                .get_or_init(|| reached_modules(self.facts, self.file))
        };
        let module = target.module.as_deref();
        module_reached(reached(), target)
            || (module.is_some_and(|module| imports.reaches(module, reference, false))
                && !module_pinned_elsewhere(self.pins(), target, module.and_then(reference_stem)))
            || self.impl_proven(target, members, reference)
    }

    fn renamed(&self) -> &Renamed<'a> {
        self.renamed.get_or_init(|| {
            let mut renamed = Renamed::default();
            let imports = self.file.resolved_imports.iter();
            let imports = imports.chain(&self.file.named_imports);
            let read = imports.filter_map(|path| {
                let members = self.facts.rust_members.get(path)?;
                if members.renames.is_empty() {
                    return None;
                }
                Some((self.facts.files.get(path)?, members))
            });
            for (through, members) in read {
                for (name, word) in &members.renames {
                    if self.has_name(word) {
                        renamed
                            .entry(name.as_str())
                            .or_default()
                            .push((word.as_str(), through));
                    }
                }
            }
            renamed
        })
    }

    /// The types whose `impl` in `target` declares `reference`, and that the file
    /// names: as they are, or renamed here or in a file it imports.
    fn named_owners<'m>(
        &'m self,
        members: Option<&'a RustMembers>,
        reference: &'m str,
    ) -> impl Iterator<Item = &'a str> + 'm
    where
        'a: 'm,
    {
        let types = members.into_iter().flat_map(move |m| m.impl_owners(reference));
        types.filter(move |&name| {
            self.has_name(name) || self.renamed().get(name).is_some_and(|list| !list.is_empty())
        })
    }

    /// The type of an `impl` in `target` is one that the file imports from that
    /// package, and it calls the member as a method or writes it after the type.
    fn impl_proven(
        &self,
        target: &LangFileFacts,
        members: Option<&'a RustMembers>,
        reference: &str,
    ) -> bool {
        let source = self.source();
        let called = source.is_some_and(|source| source.method_calls.contains(reference));
        let has_after = source.is_some_and(|source| source.has_written_after(reference));
        self.impl_proven_with(target, members, reference, called, has_after)
    }

    fn impl_proven_with(
        &self,
        target: &LangFileFacts,
        members: Option<&'a RustMembers>,
        reference: &str,
        called: bool,
        has_after: bool,
    ) -> bool {
        // Most names are neither, and then the target need not be read.
        if !called && !has_after {
            return false;
        }
        let source = self.source();
        let imported = || {
            self.file.resolved_imports.contains(&target.path)
                || self.file.named_imports.contains(&target.path)
        };
        let mut types = members.into_iter().flat_map(|m| m.impl_owners(reference));
        types.any(|name| {
            let here = self.has_name(name).then(|| {
                let words = source.into_iter().flat_map(|m| m.renamed_to(name));
                std::iter::once(name).chain(words).map(|word| (word, self.file))
            });
            let elsewhere = self.renamed().get(name).into_iter().flatten().copied();
            let mut written = here.into_iter().flatten().chain(elsewhere);
            written.any(|(word, through)| {
                (called || source.is_some_and(|s| s.is_written_after(reference, word)))
                    && (!declares(self.facts, target, name) || imported())
                    && declares_in(self.facts, through, &target.package, name)
            })
        })
    }
}

fn declares(facts: &LangFactMap, file: &LangFileFacts, name: &str) -> bool {
    let files = facts.declarations.get(name);
    files.is_some_and(|files| files.contains(&file.path))
}

/// A file that `file` imports from `package` declares `name`.
fn declares_in(
    facts: &LangFactMap,
    file: &LangFileFacts,
    package: &Option<String>,
    name: &str,
) -> bool {
    file.resolved_imports
        .iter()
        .chain(&file.named_imports)
        .filter(|path| {
            facts
                .declarations
                .get(name)
                .is_some_and(|files| files.contains(*path))
        })
        .filter_map(|path| facts.files.get(path))
        .any(|other| &other.package == package)
}
