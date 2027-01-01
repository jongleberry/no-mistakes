use super::super::http_evidence::unquote_any_string;
use std::path::PathBuf;
use tree_sitter::Node;

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Kind {
    Import,
    Export,
    Part,
    PartOf,
}

#[derive(Clone)]
pub(super) struct Directive {
    pub kind: Kind,
    pub uri: String,
    pub prefix: Option<String>,
    filters: Vec<(bool, Vec<String>)>,
    pub target: Option<PathBuf>,
}

impl Directive {
    pub fn allows(&self, name: &str) -> bool {
        self.filters
            .iter()
            .all(|(show, names)| *show == names.iter().any(|item| item == name))
    }
}

pub(super) fn child<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    let mut children = node.named_children(&mut cursor);
    children.find(|n| n.kind() == kind)
}

fn directives(node: Node<'_>, source: &str) -> Option<Vec<Directive>> {
    let (kind, node) = match node.kind() {
        "import_or_export" => {
            if let Some(import) = child(node, "library_import") {
                (Kind::Import, child(import, "import_specification")?)
            } else {
                (Kind::Export, child(node, "library_export")?)
            }
        }
        "part_directive" => (Kind::Part, node),
        "part_of_directive" => (Kind::PartOf, node),
        _ => return None,
    };
    let uri = node
        .child_by_field_name("uri")
        .or_else(|| child(node, "uri"))?;
    // A configured URI is a dependency even when another platform chooses the default.
    let mut uris = vec![child(uri, "uri").unwrap_or(uri)];
    uris.extend(
        uri.named_children(&mut uri.walk())
            .filter(|node| node.kind() == "configuration_uri")
            .filter_map(|node| child(node, "uri")),
    );
    let text = |node: Node<'_>| source[node.byte_range()].to_owned();
    let prefix = node.child_by_field_name("alias").map(text);
    let filters: Vec<_> = node
        .named_children(&mut node.walk())
        .filter(|n| n.kind() == "combinator")
        .map(|n| {
            let names = n
                .named_children(&mut n.walk())
                .filter(|id| id.kind() == "identifier")
                .map(text)
                .collect();
            (source[n.byte_range()].starts_with("show"), names)
        })
        .collect();
    Some(
        uris.into_iter()
            .filter_map(|uri| unquote_any_string(&source[uri.byte_range()]))
            .filter(|uri| !uri.starts_with("dart:") && !uri.contains('*'))
            .map(|uri| Directive {
                kind: kind.clone(),
                uri: uri.into(),
                prefix: prefix.clone(),
                filters: filters.clone(),
                target: None,
            })
            .collect(),
    )
}

pub(super) fn extract(tree: Option<&tree_sitter::Tree>, source: &str) -> Vec<Directive> {
    let Some(tree) = tree else { return Vec::new() };
    let root = tree.root_node();
    let mut cursor = root.walk();
    root.named_children(&mut cursor)
        .filter_map(|node| directives(node, source))
        .flatten()
        .collect()
}
