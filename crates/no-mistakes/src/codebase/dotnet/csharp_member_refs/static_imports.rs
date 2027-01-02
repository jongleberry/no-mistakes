use super::{clean_ident, BTreeSet, Node, Tree};

#[derive(Default)]
pub(super) struct Imports {
    aliases: Vec<(std::ops::Range<usize>, String, String)>,
    pub owners: Vec<(std::ops::Range<usize>, String)>,
}

impl Imports {
    pub fn record(&mut self, node: Node<'_>, source: &str, visibility: &mut super::Visibility) {
        let alias = node.child_by_field_name("name");
        if alias.is_none()
            && !node
                .children(&mut node.walk())
                .any(|c| c.kind() == "static")
        {
            return;
        }
        let target = node
            .named_children(&mut node.walk())
            .filter(|child| !child.is_extra())
            .last()
            .and_then(|ty| super::super::csharp_type_shape::type_shape(ty, source));
        let Some(target) = target else { return };
        let scope = node
            .parent()
            .expect("using directive has a parent")
            .byte_range();
        if let Some(alias) = alias {
            let alias = clean_ident(alias, source);
            if node
                .children(&mut node.walk())
                .any(|c| c.kind() == "global")
            {
                visibility
                    .global_aliases
                    .push((alias, target.canonical_name()));
            } else {
                self.aliases.push((scope, alias, target.canonical_name()));
            }
        } else {
            self.owners.push((scope, target.canonical_name()));
        }
    }

    // Sibling namespaces can bind the same alias to different types.
    pub fn alias(&self, receiver: Node<'_>, root: &str) -> Option<&str> {
        self.aliases
            .iter()
            .filter(|(scope, alias, _)| alias == root && scope.contains(&receiver.start_byte()))
            .min_by_key(|(scope, _, _)| scope.len())
            .map(|(_, _, target)| target.as_str())
    }

    pub fn expand(&self, receiver: Node<'_>, name: String) -> String {
        let root = name.split('.').next().unwrap_or_default();
        match self.alias(receiver, root) {
            Some(target) => format!("{target}{}", &name[root.len()..]),
            None => name,
        }
    }
}

pub(super) fn collect(
    tree: &Tree,
    source: &str,
    owners: &[(std::ops::Range<usize>, String)],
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
    owners: &[(std::ops::Range<usize>, String)],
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
            refs.extend(
                owners
                    .iter()
                    .filter(|(scope, _)| scope.contains(&node.start_byte()))
                    .map(|(_, owner)| (owner.clone(), name.clone())),
            );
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
