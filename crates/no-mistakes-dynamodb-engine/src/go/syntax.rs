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
                .map_or_else(|| package_name(path), |n| Some(text(n, source)))?;
            Some((name, path))
        })
        .collect()
}

fn package_name(path: &str) -> Option<&str> {
    let mut parts = path.rsplit('/');
    let last = parts.next()?;
    let version = |v: &str| {
        v.strip_prefix('v')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    if version(last) {
        return parts.next();
    }
    if path.starts_with("gopkg.in/") {
        return last
            .rsplit_once('.')
            .filter(|(_, v)| version(v))
            .map(|(name, _)| name);
    }
    Some(last)
}

pub fn functions(root: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    children(root).filter(|n| matches!(n.kind(), "function_declaration" | "method_declaration"))
}

// Discovery visits all bodies. Transaction membership stops at execution boundaries.
pub fn executable(function: Node<'_>, direct_only: bool) -> impl Iterator<Item = Node<'_>> {
    let mut stack: Vec<_> = function.child_by_field_name("body").into_iter().collect();
    std::iter::from_fn(move || {
        let node = stack.pop()?;
        if !direct_only
            || !matches!(
                node.kind(),
                "func_literal" | "defer_statement" | "go_statement"
            )
        {
            let start = stack.len();
            stack.extend(children(node));
            stack[start..].reverse();
        }
        Some(node)
    })
}

pub fn calls(function: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    executable(function, false).filter(|n| n.kind() == "call_expression")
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

pub fn binding(call: Node<'_>) -> Option<Node<'_>> {
    let rhs = call.parent()?;
    if rhs.kind() != "expression_list" || rhs.named_child_count() != 1 {
        return None;
    }
    let statement = rhs.parent()?;
    match statement.kind() {
        "var_spec"
            if statement.named_child_count()
                == 2 + usize::from(statement.child_by_field_name("type").is_some()) =>
        {
            statement.child_by_field_name("name")
        }
        "short_var_declaration" => {
            let lhs = statement.child_by_field_name("left")?;
            (lhs.named_child_count() == 1)
                .then(|| lhs.named_child(0))
                .flatten()
        }
        _ => None,
    }
}

// Initializers are local to their control statement, including its branches.
pub fn scope_end(id: Node<'_>) -> usize {
    std::iter::successors(id.parent(), |n| n.parent())
        .find(|n| {
            matches!(
                n.kind(),
                "block"
                    | "statement_list"
                    | "if_statement"
                    | "for_statement"
                    | "expression_switch_statement"
                    | "type_switch_statement"
            )
        })
        .map_or(id.end_byte(), |n| n.end_byte())
}
