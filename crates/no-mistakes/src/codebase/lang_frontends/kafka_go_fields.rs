use super::kafka_go_consume::receiver_type;
use super::kafka_go_imports::{Binding, Scope};
use super::source_text::SourceLanguage;
use crate::codebase::ts_source::SourceStore;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tree_sitter::Node;

#[derive(Default)]
pub(crate) struct GoPackages<'a> {
    directories: HashMap<&'a Path, Vec<&'a Path>>,
    loaded: HashMap<&'a Path, HashMap<String, Fields>>,
}

#[derive(Default)]
pub(super) struct Fields {
    names: HashMap<String, usize>,
    members: Vec<HashMap<String, Binding>>,
    pub confluent: bool,
}

impl<'a> GoPackages<'a> {
    pub(crate) fn new(files: &'a [PathBuf]) -> Self {
        let mut packages = Self::default();
        for file in files {
            if file.extension().is_some_and(|ext| ext == "go") {
                if let Some(dir) = file.parent() {
                    packages.directories.entry(dir).or_default().push(file);
                }
            }
        }
        packages
    }

    // A method's file need not import the client. Only inspect sibling
    // declarations for directories with a candidate subscription.
    pub(super) fn fields(
        &mut self,
        path: &Path,
        sources: &SourceStore,
        root: Node<'_>,
        source: &str,
    ) -> Option<&Fields> {
        let package = package_name(root, source)?;
        let (&dir, files) = self.directories.get_key_value(path.parent()?)?;
        let packages = self.loaded.entry(dir).or_insert_with(|| {
            let mut packages = HashMap::<String, Fields>::new();
            for file in files {
                let Ok(text) =
                    SourceStore::read_any_encoding(Some(sources), file).map_err(|error| {
                        sources.record_unread_source(file, SourceLanguage::Queue, &error);
                    })
                else {
                    continue;
                };
                if !text.contains("struct") {
                    continue;
                }
                let Some(tree) = sources.go_tree(file, &text) else {
                    continue;
                };
                let node = tree.root_node();
                if let Some(name) = package_name(node, &text) {
                    packages
                        .entry(name.to_owned())
                        .or_default()
                        .collect(node, &text);
                }
            }
            packages
        });
        packages.get(package)
    }
}

fn package_name<'a>(root: Node<'_>, source: &'a str) -> Option<&'a str> {
    let mut cursor = root.walk();
    let clause = root
        .named_children(&mut cursor)
        .find(|n| n.kind() == "package_clause")?;
    Some(&source[clause.named_child(0)?.byte_range()])
}

impl Fields {
    fn collect(&mut self, root: Node<'_>, source: &str) {
        let scope = Scope::imports(root, source, None);
        self.confluent |= scope.confluent;
        for decl in root
            .named_children(&mut root.walk())
            .filter(|n| n.kind() == "type_declaration")
        {
            for spec in decl.named_children(&mut decl.walk()) {
                self.structure(spec, &scope);
            }
        }
    }

    fn structure(&mut self, spec: Node<'_>, scope: &Scope<'_>) -> Option<()> {
        let ty = spec.child_by_field_name("type")?;
        if ty.kind() != "struct_type" {
            return None;
        }
        let name = scope.text(spec.child_by_field_name("name")?);
        let list = ty.named_child(0)?;
        let mut members = HashMap::new();
        for field in list.named_children(&mut list.walk()) {
            let Some(ty) = field.child_by_field_name("type") else {
                continue;
            };
            // Imported fields may be aliases or interfaces outside this package.
            let binding = receiver_type(ty, scope, Binding::Unknown);
            for name in field.children_by_field_name("name", &mut field.walk()) {
                members.insert(scope.text(name).to_owned(), binding);
            }
        }
        let index = self.members.len();
        self.members.push(members);
        // Conflicting build variants must not pick a winner by file order.
        self.names
            .entry(name.to_owned())
            .and_modify(|id| self.members[*id].clear())
            .or_insert(index);
        Some(())
    }

    pub fn binding(&self, name: &str) -> Option<Binding> {
        self.names.get(name).copied().map(Binding::Struct)
    }

    pub fn field(&self, id: usize, name: &str) -> Binding {
        self.members[id]
            .get(name)
            .copied()
            .unwrap_or(Binding::Unknown)
    }
}
