use super::facts::SubjectSymbols;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Language, Node, Parser, Tree};

mod php_symbols;
pub(super) use php_symbols::php;

pub(super) fn go(source: &str) -> Option<SubjectSymbols> {
    let tree = parse(tree_sitter_go::LANGUAGE.into(), source)?;
    let root = tree.root_node();
    let namespace = children(root)
        .find(|node| node.kind() == "package_clause")
        .and_then(|node| children(node).next())
        .and_then(|node| text(node, source))?;
    let mut symbols = SubjectSymbols {
        namespace: namespace.to_owned(),
        ..Default::default()
    };
    let mut bindings: BTreeMap<usize, BTreeSet<&str>> = BTreeMap::new();
    let mut references = Vec::new();
    walk(root, |node| {
        let Some(parent) = node.parent() else { return };
        match node.kind() {
            "function_declaration"
            | "type_spec"
            | "var_spec"
            | "const_spec"
            | "parameter_declaration"
            | "variadic_parameter_declaration" => {
                let mut cursor = node.walk();
                for name in node
                    .children_by_field_name("name", &mut cursor)
                    .filter_map(|name| text(name, source))
                {
                    if let Some(scope) = local_go_scope(node) {
                        bindings.entry(scope.id()).or_default().insert(name);
                    } else if node.kind() != "parameter_declaration" {
                        symbols.declarations.insert(name.to_owned());
                    }
                }
            }
            "short_var_declaration" => {
                if let (Some(scope), Some(left)) =
                    (local_go_scope(node), node.child_by_field_name("left"))
                {
                    let names = children(left)
                        .filter(|node| node.kind() == "identifier")
                        .filter_map(|node| text(node, source));
                    bindings.entry(scope.id()).or_default().extend(names);
                }
            }
            "call_expression" => {
                if let Some(function) = node
                    .child_by_field_name("function")
                    .filter(|node| node.kind() == "identifier")
                {
                    if let Some(name) = text(function, source) {
                        references.push((node, name));
                    }
                }
            }
            "identifier" if is_go_value_use(node, parent) => {
                if let Some(name) = text(node, source) {
                    references.push((node, name));
                }
            }
            "type_identifier"
                if parent.kind() != "qualified_type"
                    && parent.child_by_field_name("name") != Some(node) =>
            {
                if let Some(name) = text(node, source) {
                    references.push((node, name));
                }
            }
            _ => {}
        }
    });
    for (node, name) in references {
        if !ancestors(node).any(|scope| {
            bindings
                .get(&scope.id())
                .is_some_and(|names| names.contains(name))
        }) {
            symbols.references.insert(name.to_owned());
        }
    }
    Some(symbols)
}

fn is_go_value_use(node: Node<'_>, parent: Node<'_>) -> bool {
    match parent.kind() {
        "expression_list" => parent.parent().is_some_and(|container| {
            !matches!(
                container.kind(),
                "short_var_declaration" | "assignment_statement"
            ) || container.child_by_field_name("left") != Some(parent)
        }),
        "binary_expression"
        | "unary_expression"
        | "index_expression"
        | "parenthesized_expression"
        | "argument_list"
        | "return_statement" => parent.child_by_field_name("name") != Some(node),
        _ => false,
    }
}

fn local_go_scope(node: Node<'_>) -> Option<Node<'_>> {
    ancestors(node).find(|ancestor| {
        matches!(
            ancestor.kind(),
            "block"
                | "function_declaration"
                | "method_declaration"
                | "func_literal"
                | "if_statement"
                | "for_statement"
        )
    })
}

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
