use super::facts::SubjectSymbols;
use tree_sitter::{Language, Node, Parser, Tree};

mod go_symbols;
mod php_symbols;
pub(super) use go_symbols::go;
pub(super) use php_symbols::php;

pub(super) fn java(source: &str) -> Option<SubjectSymbols> {
    let tree = parse(tree_sitter_java::LANGUAGE.into(), source)?;
    let mut symbols = SubjectSymbols::default();
    walk(tree.root_node(), |node| {
        let Some(parent) = node.parent() else { return };
        let simple_type =
            node.kind() == "type_identifier" && parent.kind() != "scoped_type_identifier";
        let static_receiver = node.kind() == "identifier"
            && matches!(parent.kind(), "field_access" | "method_invocation")
            && parent.child_by_field_name("object") == Some(node);
        let qualified_receiver = node.kind() == "field_access"
            && matches!(parent.kind(), "field_access" | "method_invocation")
            && parent.child_by_field_name("object") == Some(node);
        if qualified_receiver {
            if let Some(name) =
                text(node, source).map(|name| name.split_whitespace().collect::<String>())
            {
                if name.split('.').all(|part| {
                    !part.is_empty()
                        && part
                            .chars()
                            .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
                }) {
                    symbols.references.insert(name);
                }
            }
        }
        let qualified =
            node.kind() == "scoped_type_identifier" && parent.kind() != "scoped_type_identifier";
        if qualified {
            if let Some(name) = text(node, source) {
                symbols.references.insert(name.split_whitespace().collect());
            }
        }
        if simple_type || static_receiver {
            if let Some(name) = text(node, source) {
                symbols.references.insert(name.to_owned());
            }
        }
    });
    Some(symbols)
}

fn parse(language: Language, source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&language).ok()?;
    parser.parse(source, None)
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

fn children(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..node.named_child_count())
        .filter_map(move |i| node.named_child(u32::try_from(i).ok()?))
        .filter(|node| !node.is_extra())
}

fn ancestors(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    std::iter::successors(node.parent(), |node| node.parent())
}

fn text<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    source.get(node.byte_range())
}
