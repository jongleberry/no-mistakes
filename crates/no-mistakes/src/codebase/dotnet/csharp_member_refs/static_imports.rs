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
    if matches!(
        node.kind(),
        "parameter" | "variable_declarator" | "declaration_pattern"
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
    ) {
        locals.truncate(mark);
    }
}
