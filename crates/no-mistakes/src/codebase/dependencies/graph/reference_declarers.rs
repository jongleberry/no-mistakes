/// A file that declares names, with what every pair asks of it read once. A
/// pass over (file, name, declaring file) then looks up no path.
struct Declarer<'a> {
    file: &'a LangFileFacts,
    members: Option<&'a RustMembers>,
    packages: Option<Vec<&'a str>>,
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

/// `other` is in another package, one that `packages` can use.
fn reaches_package(facts: &LangFactMap, packages: &[&str], other: Option<&[&str]>) -> bool {
    name_match(facts, Some(packages), other) == NameMatch::Reached
}
