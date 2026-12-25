/// What one file writes, for judging names in another package. Each part is read
/// once, when the first name asks for it.
struct Written<'a> {
    facts: &'a LangFactMap,
    file: &'a LangFileFacts,
    reached: std::cell::OnceCell<Vec<(&'a str, &'a str)>>,
    pins: std::cell::OnceCell<Vec<(&'a str, &'a str)>>,
    names: std::cell::OnceCell<crate::fx::FxHashSet<&'a str>>,
    renamed: std::cell::OnceCell<Renamed<'a>>,
    source: std::cell::OnceCell<Option<&'a RustMembers>>,
}

/// For each name that an imported file renames, the new word, where this file
/// writes it, and the file that renames it.
type Renamed<'a> = crate::fx::FxHashMap<&'a str, Vec<(&'a str, &'a LangFileFacts)>>;

/// A type with an `impl` of the name asked about, as this file may write it.
struct Owner<'a> {
    name: &'a str,
    word: &'a str,
    /// The file whose imports say which type the word is.
    through: &'a LangFileFacts,
}

impl<'a> Written<'a> {
    fn new(facts: &'a LangFactMap, file: &'a LangFileFacts) -> Self {
        Self {
            facts,
            file,
            reached: Default::default(),
            pins: Default::default(),
            names: Default::default(),
            renamed: Default::default(),
            source: Default::default(),
        }
    }

    fn source(&self) -> Option<&'a RustMembers> {
        let read = || self.facts.rust_members.get(&self.file.path);
        *self.source.get_or_init(read)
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
        let pins = || self.pins.get_or_init(|| module_pins(self.facts, self.file));
        let module = target.module.as_deref();
        module_reached(reached(), target)
            || (module.is_some_and(|module| imports.reaches(module, reference, false))
                && !module_pinned_elsewhere(pins(), target))
            || self.impl_proven(target, members, reference)
    }

    fn names(&self) -> &crate::fx::FxHashSet<&'a str> {
        self.names
            .get_or_init(|| self.file.references.iter().map(String::as_str).collect())
    }

    fn renamed(&self) -> &Renamed<'a> {
        self.renamed.get_or_init(|| {
            let mut renamed = Renamed::default();
            let imports = self.file.resolved_imports.iter();
            let imports = imports.chain(&self.file.named_imports);
            let read = imports.filter_map(|path| {
                let through = self.facts.files.get(path)?;
                Some((through, self.facts.rust_members.get(path)?))
            });
            for (through, members) in read {
                for (name, words) in &members.renames {
                    let written = words.iter().map(String::as_str);
                    let written = written.filter(|word| self.names().contains(word));
                    let found = renamed.entry(name.as_str()).or_default();
                    found.extend(written.map(|word| (word, through)));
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
        reference: &str,
    ) -> impl Iterator<Item = Owner<'a>> + 'm
    where
        'a: 'm,
    {
        let types = members.and_then(|members| members.impl_members.get(reference));
        types.into_iter().flatten().flat_map(move |name| {
            let name = name.as_str();
            let here = self.names().contains(name).then(|| {
                let source = self.source();
                let renames = source.and_then(|members| members.renames.get(name));
                let words = renames.into_iter().flatten().map(String::as_str);
                std::iter::once(name)
                    .chain(words)
                    .map(move |word| (word, self.file))
            });
            let elsewhere = self.renamed().get(name).into_iter().flatten().copied();
            let written = here.into_iter().flatten().chain(elsewhere);
            written.map(move |(word, through)| Owner {
                name,
                word,
                through,
            })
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
        let after = source.and_then(|source| source.written_after.get(reference));
        // Most names are neither, and then the target need not be read.
        if !called && after.is_none() {
            return false;
        }
        let imported = || {
            self.file.resolved_imports.contains(&target.path)
                || self.file.named_imports.contains(&target.path)
        };
        self.named_owners(members, reference).any(|owner| {
            // A type that `target` declares itself is another one of that name,
            // unless the file imports `target`.
            (called || after.is_some_and(|words| words.contains(owner.word)))
                && (!declares(self.facts, target, owner.name) || imported())
                && declares_in(self.facts, owner.through, &target.package, owner.name)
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
