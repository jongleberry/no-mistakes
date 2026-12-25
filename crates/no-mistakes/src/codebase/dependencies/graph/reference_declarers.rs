/// A file that declares names, with what every pair asks of it read once. A
/// pass over (file, name, declaring file) then looks up no path.
struct Declarer<'a> {
    file: &'a LangFileFacts,
    members: Option<&'a RustMembers>,
    packages: Option<Vec<&'a str>>,
    stem: Option<&'a str>,
}

/// Every file in the order of the facts, and the ones that declare each name.
/// The emitter and the passes for undecided names all read this index.
struct Declarers<'a> {
    files: Vec<Declarer<'a>>,
    names: crate::fx::FxHashMap<&'a str, Vec<usize>>,
}

impl<'a> Declarers<'a> {
    fn new(facts: &'a LangFactMap, kind: EdgeKind) -> Self {
        let mut ids = crate::fx::fx_map();
        let mut files = Vec::new();
        for (path, file) in &facts.files {
            ids.insert(path, files.len());
            files.push(Declarer {
                file,
                members: facts.rust_members.get(path),
                packages: compiling_packages(kind, facts, file, &[]),
                stem: file.module.as_deref().and_then(reference_stem),
            });
        }
        let mut names = crate::fx::fx_map();
        for (name, paths) in &facts.declarations {
            let found = paths.iter().filter_map(|path| ids.get(path).copied());
            names.insert(name.as_str(), found.collect());
        }
        Self { files, names }
    }

    fn of<'d>(&'d self, name: &str) -> impl Iterator<Item = (usize, &'d Declarer<'a>)> {
        let ids = self.names.get(name).into_iter().flatten();
        ids.map(|&id| (id, &self.files[id]))
    }
}

/// Every file in the order of the facts, indexed by module and stem for
/// matching undecided Rust names without building a declaration-name map.
struct GapIndex<'a> {
    files: Vec<Declarer<'a>>,
    modules: crate::fx::FxHashMap<&'a str, Vec<usize>>,
    stems: crate::fx::FxHashMap<Option<&'a str>, Vec<usize>>,
}

impl<'a> GapIndex<'a> {
    fn new(facts: &'a LangFactMap, kind: EdgeKind) -> Self {
        let mut files = Vec::with_capacity(facts.files.len());
        let mut modules: crate::fx::FxHashMap<&'a str, Vec<usize>> = crate::fx::fx_map();
        let mut stems: crate::fx::FxHashMap<Option<&'a str>, Vec<usize>> = crate::fx::fx_map();
        for (id, (path, file)) in facts.files.iter().enumerate() {
            files.push(Declarer {
                file,
                members: facts.rust_members.get(path),
                packages: compiling_packages(kind, facts, file, &[]),
                stem: file.module.as_deref().and_then(reference_stem),
            });
            if let Some(module) = file.module.as_deref() {
                modules.entry(module).or_default().push(id);
                stems.entry(reference_stem(module)).or_default().push(id);
            }
        }
        Self {
            files,
            modules,
            stems,
        }
    }
    fn candidates(&self, file: &LangFileFacts, imports: &ReferenceImports<'_>) -> Vec<usize> {
        let mut ids = Vec::new();
        let modules = file
            .module
            .as_deref()
            .into_iter()
            .chain(imports.open_modules.iter().copied())
            .chain(imports.qualified.iter().map(|(module, _)| *module));
        for module in modules {
            if let Some(hits) = self.modules.get(module) {
                ids.extend_from_slice(hits);
            }
        }
        for stem in &imports.stems {
            if let Some(hits) = self.stems.get(stem) {
                ids.extend_from_slice(hits);
            }
        }
        ids.sort_unstable();
        ids.dedup();
        ids
    }
}

/// `other` is in another package, one that `packages` can use.
fn reaches_package(facts: &LangFactMap, packages: &[&str], other: Option<&[&str]>) -> bool {
    name_match(facts, Some(packages), other) == NameMatch::Reached
}
