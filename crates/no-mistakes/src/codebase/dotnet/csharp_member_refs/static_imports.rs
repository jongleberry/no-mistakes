use super::{clean_ident, BTreeSet, Node, Tree};

pub(super) fn collect(
    tree: &Tree,
    source: &str,
    owners: &BTreeSet<String>,
    refs: &mut BTreeSet<(String, String)>,
) {
    if owners.is_empty() {
        return;
    }
    visit(tree.root_node(), source, owners, refs, &mut Vec::new());
}

fn visit(
    node: Node<'_>,
    source: &str,
    owners: &BTreeSet<String>,
    refs: &mut BTreeSet<(String, String)>,
    locals: &mut Vec<String>,
) {
    let mark = locals.len();
    if node.kind() == "foreach_statement" {
        if let Some(ty) = node.child_by_field_name("type") {
            visit(ty, source, owners, refs, locals);
        }
        if let Some(right) = node.child_by_field_name("right") {
            visit(right, source, owners, refs, locals);
        }
        if let Some(left) = node.child_by_field_name("left") {
            collect_pattern_locals(left, source, locals);
        }
        if let Some(body) = node.child_by_field_name("body") {
            visit(body, source, owners, refs, locals);
        }
        locals.truncate(mark);
        return;
    }
    if matches!(
        node.kind(),
        "parameter" | "variable_declarator" | "declaration_pattern" | "catch_declaration"
    ) {
        locals.extend(
            node.child_by_field_name("name")
                .map(|name| clean_ident(name, source)),
        );
    }
    if node.kind() == "identifier" {
        let parent = node.parent().unwrap();
        let name = clean_ident(node, source);
        if parent.child_by_field_name("name") != Some(node)
            && !matches!(
                parent.kind(),
                "qualified_name" | "using_directive" | "namespace_declaration"
            )
            && !locals.contains(&name)
        {
            refs.extend(owners.iter().map(|owner| (owner.clone(), name.clone())));
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        visit(child, source, owners, refs, locals);
    }
    if matches!(
        node.kind(),
        "block"
            | "method_declaration"
            | "local_function_statement"
            | "lambda_expression"
            | "constructor_declaration"
            | "for_statement"
            | "using_statement"
            | "catch_clause"
            | "fixed_statement"
    ) {
        locals.truncate(mark);
    }
}

fn collect_pattern_locals(node: Node<'_>, source: &str, locals: &mut Vec<String>) {
    if node.kind() == "identifier" {
        locals.push(clean_ident(node, source));
        return;
    }
    if let Some(name) = node.child_by_field_name("name") {
        collect_pattern_locals(name, source, locals);
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_pattern_locals(child, source, locals);
    }
}
