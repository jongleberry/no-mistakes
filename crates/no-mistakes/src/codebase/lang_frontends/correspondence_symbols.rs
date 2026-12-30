use super::facts::SubjectSymbols;
use tree_sitter::{Language, Node, Parser};

mod go_symbols;
mod php_symbols;
pub(super) use go_symbols::go_names;
#[cfg(test)]
pub(super) use php_symbols::php;
pub(super) use php_symbols::php_symbols;
pub use php_symbols::phpunit_classes;

pub(super) fn java(source: &str) -> Option<SubjectSymbols> {
    parsed(tree_sitter_java::LANGUAGE.into(), source, |root| {
        Some(java_symbols(root, source))
    })
}

pub(super) fn java_symbols(root: Node<'_>, source: &str) -> SubjectSymbols {
    let mut symbols = SubjectSymbols::default();
    walk_children(root, |parent, node| {
        let named = match node.kind() {
            "import_declaration" => static_import_owner(node),
            "annotation" | "marker_annotation" => node.child_by_field_name("name"),
            _ => None,
        };
        if let Some(name) = named {
            symbols
                .references
                .insert(text(name, source).split_whitespace().collect());
            return;
        }
        // Outer.Inner depends on the file that declares Outer.
        let simple_type = node.kind() == "type_identifier"
            && (parent.kind() != "scoped_type_identifier" || parent.named_child(0) == Some(node));
        let static_receiver = node.kind() == "identifier"
            && matches!(parent.kind(), "field_access" | "method_invocation")
            && parent.child_by_field_name("object") == Some(node);
        let qualified_receiver = node.kind() == "field_access"
            && matches!(parent.kind(), "field_access" | "method_invocation")
            && parent.child_by_field_name("object") == Some(node);
        if qualified_receiver {
            let name: String = text(node, source).split_whitespace().collect();
            if name.split('.').all(|part| {
                !part.is_empty()
                    && part
                        .chars()
                        .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
            }) {
                symbols.references.insert(name);
            }
        }
        let qualified =
            node.kind() == "scoped_type_identifier" && parent.kind() != "scoped_type_identifier";
        if qualified {
            symbols
                .references
                .insert(text(node, source).split_whitespace().collect());
        }
        if simple_type || static_receiver {
            symbols.references.insert(text(node, source).to_owned());
        }
    });
    symbols
}

/// A static import ends in either a member name or a separate wildcard.
fn static_import_owner(import: Node<'_>) -> Option<Node<'_>> {
    if !import
        .children(&mut import.walk())
        .any(|child| child.kind() == "static")
    {
        return None;
    }
    let mut parts = children(import);
    let name = parts.next()?;
    if parts.any(|part| part.kind() == "asterisk") {
        Some(name)
    } else {
        name.child_by_field_name("scope")
    }
}

/// A parse can fail at runtime (timeout, cancellation); that file is skipped.
pub(super) fn parsed<T>(
    language: Language,
    source: &str,
    visit: impl FnOnce(Node<'_>) -> Option<T>,
) -> Option<T> {
    let mut parser = Parser::new();
    parser
        .set_language(&language)
        .expect("bundled grammar matches the tree-sitter ABI");
    parser
        .parse(source, None)
        .and_then(|tree| visit(tree.root_node()))
}

fn walk<'tree>(root: Node<'tree>, mut visit: impl FnMut(Node<'tree>)) {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        visit(node);
        let mut cursor = node.walk();
        pending.extend(
            node.named_children(&mut cursor)
                .filter(|child| !child.is_extra()),
        );
    }
}

// Tree-sitter searches down from the root for Node::parent(). The cursor
// already gives us the parent of each named child during this traversal.
fn walk_children<'tree>(root: Node<'tree>, mut visit: impl FnMut(Node<'tree>, Node<'tree>)) {
    let mut pending = vec![root];
    while let Some(parent) = pending.pop() {
        let mut cursor = parent.walk();
        for child in parent
            .named_children(&mut cursor)
            .filter(|child| !child.is_extra())
        {
            visit(parent, child);
            pending.push(child);
        }
    }
}

fn children(node: Node<'_>) -> std::vec::IntoIter<Node<'_>> {
    let mut cursor = node.walk();
    #[expect(
        clippy::needless_collect,
        reason = "local TreeCursor cannot outlive this function so children must be collected"
    )]
    let named: Vec<_> = node
        .named_children(&mut cursor)
        .filter(|node| !node.is_extra())
        .collect();
    named.into_iter()
}

fn ancestors(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    std::iter::successors(node.parent(), |node| node.parent())
}

fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    &source[node.byte_range()]
}
