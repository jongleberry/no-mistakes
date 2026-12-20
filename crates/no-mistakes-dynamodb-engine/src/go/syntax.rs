//! Narrow Go syntax shared by native policy consumers.
use tree_sitter::{Node, Parser, Tree};

pub fn parse(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_go::LANGUAGE.into()).ok()?;
    parser.parse(source, None)
}

pub fn children(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..node.named_child_count() as u32)
        .filter_map(move |i| node.named_child(i))
        .filter(|n| !n.is_extra())
}

pub fn text<'s>(node: Node<'_>, source: &'s str) -> &'s str {
    &source[node.byte_range()]
}

pub fn literal<'s>(node: Node<'_>, source: &'s str) -> Option<&'s str> {
    if node.kind() != "interpreted_string_literal" {
        return None;
    }
    let value = text(node, source).strip_prefix('"')?.strip_suffix('"')?;
    (!value.contains('\\')).then_some(value)
}

pub fn imports<'s>(root: Node<'_>, source: &'s str) -> Vec<(&'s str, &'s str)> {
    children(root)
        .filter(|n| n.kind() == "import_declaration")
        .flat_map(children)
        .flat_map(|n| {
            if n.kind() == "import_spec_list" {
                children(n).collect()
            } else {
                vec![n]
            }
        })
        .filter_map(|spec| {
            let path = literal(spec.child_by_field_name("path")?, source)?;
            let name = spec
                .child_by_field_name("name")
                .map_or_else(|| path.rsplit('/').next(), |n| Some(text(n, source)))?;
            Some((name, path))
        })
        .collect()
}

pub fn statements(function: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    function
        .child_by_field_name("body")
        .into_iter()
        .flat_map(children)
        .filter(|n| n.kind() == "statement_list")
        .flat_map(children)
}

pub fn call(statement: Node<'_>) -> Option<Node<'_>> {
    let expr = match statement.kind() {
        "expression_statement" => statement.named_child(0)?,
        "assignment_statement" | "short_var_declaration" => {
            let rhs = statement.child_by_field_name("right")?;
            if rhs.named_child_count() != 1 {
                return None;
            }
            rhs.named_child(0)?
        }
        _ => return None,
    };
    (expr.kind() == "call_expression").then_some(expr)
}

pub fn selector<'s>(call: Node<'_>, source: &'s str) -> Option<(&'s str, &'s str)> {
    let fun = call.child_by_field_name("function")?;
    let receiver = fun.child_by_field_name("operand")?;
    if receiver.kind() != "identifier" {
        return None;
    }
    Some((
        text(receiver, source),
        text(fun.child_by_field_name("field")?, source),
    ))
}

pub fn arg(call: Node<'_>, index: usize) -> Option<Node<'_>> {
    children(call.child_by_field_name("arguments")?).nth(index)
}

// Reject shadowing, reassignment and address escapes anywhere in the function.
pub fn stable(function: Node<'_>, source: &str, name: &str, declaration: Option<Node<'_>>) -> bool {
    let mut stack: Vec<_> = children(function)
        .filter(|node| Some(*node) != function.child_by_field_name("name"))
        .collect();
    while let Some(node) = stack.pop() {
        if node.kind() == "identifier" && text(node, source) == name && Some(node) != declaration {
            let Some(parent) = node.parent() else {
                return false;
            };
            // Passing a pointer value by value cannot rebind the local variable.
            if declaration.is_some() && parent.kind() == "argument_list" {
                continue;
            }
            if parent.kind() != "selector_expression"
                || parent.child_by_field_name("operand") != Some(node)
            {
                return false;
            }
        }
        stack.extend(children(node));
    }
    true
}

pub fn binding(statement: Node<'_>) -> Option<Node<'_>> {
    if statement.kind() != "short_var_declaration" {
        return None;
    }
    let lhs = statement.child_by_field_name("left")?;
    if lhs.named_child_count() != 1 {
        return None;
    }
    lhs.named_child(0)
}
