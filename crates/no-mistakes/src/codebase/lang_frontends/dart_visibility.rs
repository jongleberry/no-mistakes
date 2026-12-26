use super::directives::{Directive, Kind};
use super::LangFactMap;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use tree_sitter::Node;

#[path = "dart_scope.rs"]
mod bindings;

pub(super) struct Library {
    path: PathBuf,
    directives: Vec<Directive>,
    pub uses: BTreeMap<String, BTreeSet<Option<String>>>,
}

impl Library {
    pub fn new(
        path: &Path,
        directives: Vec<Directive>,
        tree: Option<&tree_sitter::Tree>,
        source: &str,
    ) -> Self {
        let mut library = Self {
            path: path.to_owned(),
            directives,
            uses: BTreeMap::new(),
        };
        if let Some(tree) = tree {
            library.collect_uses(tree.root_node(), source);
        }
        library
    }

    fn collect_uses(&mut self, node: Node<'_>, source: &str) {
        let mut pending = vec![node];
        while let Some(node) = pending.pop() {
            match node.kind() {
                "import_or_export" | "part_directive" | "part_of_directive" | "library_name" => {}
                "type_identifier" | "identifier" => {
                    let name = &source[node.byte_range()];
                    if !name.starts_with(|ch: char| ch.is_ascii_uppercase()) {
                        continue;
                    }
                    let mut before = std::iter::successors(node.prev_sibling(), Node::prev_sibling)
                        .filter(|n| !n.is_extra());
                    let prefix = before
                        .next()
                        .filter(|n| n.kind() == ".")
                        .and_then(|_| before.next())
                        .map(|n| source[n.byte_range()].to_owned());
                    if prefix.is_none() && bindings::type_parameter(node, name, source) {
                        continue;
                    }
                    self.uses.entry(name.to_owned()).or_default().insert(prefix);
                }
                _ => {
                    pending.extend(node.named_children(&mut node.walk()));
                }
            }
        }
    }

    fn targets<'a>(
        &'a self,
        kind: Kind,
        name: &'a str,
    ) -> impl Iterator<Item = (&'a Directive, &'a Path)> {
        self.directives.iter().filter_map(move |directive| {
            (directive.kind == kind && directive.allows(name))
                .then_some((directive, directive.target.as_deref()?))
        })
    }
}

#[derive(Default)]
struct Scope {
    files: BTreeMap<PathBuf, Library>,
    owners: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
}

impl Scope {
    fn declarations(
        &self,
        file: &Library,
        name: &str,
        prefixes: &BTreeSet<Option<String>>,
        declared: &BTreeSet<PathBuf>,
    ) -> BTreeSet<PathBuf> {
        let Some(owners) = self.owners.get(&file.path) else {
            return self.visible(file, file, name, prefixes, declared);
        };
        owners
            .iter()
            .flat_map(|path| self.visible(file, &self.files[path], name, prefixes, declared))
            .collect()
    }

    fn visible(
        &self,
        file: &Library,
        owner: &Library,
        name: &str,
        prefixes: &BTreeSet<Option<String>>,
        declared: &BTreeSet<PathBuf>,
    ) -> BTreeSet<PathBuf> {
        let mut found = BTreeSet::new();
        let mut add_library = |library: &Library| {
            let mut local = false;
            let parts = library.targets(Kind::Part, name).map(|(_, path)| path);
            for path in std::iter::once(library.path.as_path()).chain(parts) {
                if declared.contains(path) {
                    if path != file.path {
                        found.insert(path.to_owned());
                    }
                    local = true;
                }
            }
            local
        };
        let is_prefix = owner
            .directives
            .iter()
            .any(|directive| directive.prefix.as_deref() == Some(name));
        let shadowed = is_prefix || (prefixes.contains(&None) && add_library(owner));
        let mut pending: Vec<_> = owner
            .targets(Kind::Import, name)
            .filter(|(directive, _)| {
                (!shadowed || directive.prefix.is_some()) && prefixes.contains(&directive.prefix)
            })
            .map(|(_, path)| path)
            .collect();
        // A library exposes its own parts and exports, never its imports.
        let mut visited = BTreeSet::new();
        while let Some(path) = pending.pop() {
            if visited.insert(path) {
                let library = &self.files[path];
                if !add_library(library) {
                    pending.extend(library.targets(Kind::Export, name).map(|(_, path)| path));
                }
            }
        }
        found
    }
}

pub(super) fn resolve(facts: &mut LangFactMap, libraries: Vec<Library>) {
    let mut scope = Scope::default();
    for mut library in libraries {
        let mut imports = BTreeSet::new();
        library.directives = bindings::resolve_directives(facts, &library.path, library.directives);
        for directive in &library.directives {
            let path = directive.target.as_ref().expect("resolved Dart directive");
            match directive.kind {
                Kind::Part => {
                    scope
                        .owners
                        .entry(path.clone())
                        .or_default()
                        .insert(library.path.clone());
                }
                Kind::PartOf => {
                    scope
                        .owners
                        .entry(library.path.clone())
                        .or_default()
                        .insert(path.clone());
                }
                _ => {}
            }
            imports.insert(path.clone());
        }
        facts
            .files
            .get_mut(&library.path)
            .expect("indexed Dart file")
            .resolved_imports = imports.into_iter().collect();
        scope.files.insert(library.path.clone(), library);
    }
    facts.resolved_references = scope
        .files
        .par_iter()
        .filter_map(|(path, file)| {
            let mut references = BTreeMap::new();
            for (name, prefixes) in &file.uses {
                if let Some(declared) = facts.declarations.get(name) {
                    let found = scope.declarations(file, name, prefixes, declared);
                    if !found.is_empty() {
                        references.insert(name.clone(), found);
                    }
                }
            }
            (!references.is_empty()).then(|| (path.clone(), references))
        })
        .collect();
}
