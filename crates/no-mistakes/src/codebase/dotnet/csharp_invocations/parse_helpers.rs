use super::types::{
    CSharpFileInvocations, CSharpNamespaceUsing, CSharpStaticUsing, CSharpUsingAlias, Parameter,
};
use tree_sitter::Node;

pub(super) fn clean_ident(raw: &str) -> String {
    raw.trim().trim_start_matches('@').to_string()
}

pub(super) fn callable_type_arity(node: Node<'_>) -> usize {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if matches!(child.kind(), "type_argument_list" | "type_parameter_list") {
            let mut inner = child.walk();
            return child.named_children(&mut inner).count();
        }
    }
    0
}

pub(super) fn callable_ident_name(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "identifier" => {
            let name = clean_ident(&source[node.byte_range()]);
            (!name.is_empty()).then_some(name)
        }
        "generic_name" => {
            let mut cursor = node.walk();
            let found = node
                .named_children(&mut cursor)
                .find(|c| c.kind() == "identifier")
                .map(|c| clean_ident(&source[c.byte_range()]))
                .filter(|s| !s.is_empty());
            found
        }
        _ => None,
    }
}

pub(super) fn qualified_type_name(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "identifier" => {
            let name = clean_ident(&source[node.byte_range()]);
            (name != "var" && !name.is_empty()).then_some(name)
        }
        "generic_name" => callable_ident_name(node, source).map(|name| type_with_arity(name, node)),
        "predefined_type" => Some(source[node.byte_range()].to_owned()),
        "nullable_type" => {
            let inner = node.named_child(0)?;
            let mut name = qualified_type_name(inner, source)?;
            if inner.kind() == "predefined_type" && name != "string" && name != "object" {
                name.push('?');
            }
            Some(name)
        }
        "qualified_name" | "alias_qualified_name" => {
            let left = node
                .child_by_field_name("qualifier")
                .or_else(|| node.child_by_field_name("alias"))
                .and_then(|n| qualified_type_name(n, source));
            let right = node
                .child_by_field_name("name")
                .and_then(|n| qualified_type_name(n, source))?;
            match left {
                Some(prefix) if prefix != "global" => Some(format!("{prefix}.{right}")),
                _ => Some(right),
            }
        }
        _ => None,
    }
}

pub(super) fn record_using_directive(
    node: Node<'_>,
    source: &str,
    enclosing_namespace: Option<String>,
    conditional: bool,
    out: &mut CSharpFileInvocations,
) {
    let mut cursor = node.walk();
    let is_global = node.children(&mut cursor).any(|c| c.kind() == "global");
    let mut static_cursor = node.walk();
    let is_static = node
        .children(&mut static_cursor)
        .any(|c| c.kind() == "static");
    let mut eq_cursor = node.walk();
    let has_equals = node.children(&mut eq_cursor).any(|c| c.kind() == "=");
    let mut named = node.walk();
    let parts: Vec<Node<'_>> = node
        .named_children(&mut named)
        .filter(|c| !c.is_extra())
        .collect();
    if has_equals && parts.len() >= 2 {
        let alias = clean_ident(&source[parts[0].byte_range()]);
        if let Some(target) = qualified_type_name(*parts.last().expect("non-empty"), source) {
            if !alias.is_empty() {
                out.using_aliases.push(CSharpUsingAlias {
                    alias,
                    target,
                    enclosing_namespace,
                    conditional,
                    is_global,
                });
            }
        }
    } else if is_static {
        if let Some(target) = parts.last().and_then(|n| qualified_type_name(*n, source)) {
            out.static_usings.push(CSharpStaticUsing {
                target,
                enclosing_namespace,
                conditional,
                is_global,
            });
        }
    } else if let Some(namespace) = parts.last().and_then(|n| qualified_type_name(*n, source)) {
        out.namespace_usings.push(CSharpNamespaceUsing {
            namespace,
            enclosing_namespace,
            conditional,
            is_global,
        });
    }
}

pub(super) fn parameters(node: Node<'_>, source: &str) -> Vec<Parameter> {
    let mut cursor = node.walk();
    let Some(list) = node
        .named_children(&mut cursor)
        .find(|c| c.kind() == "parameter_list")
    else {
        return Vec::new();
    };
    let mut p_cursor = list.walk();
    list.named_children(&mut p_cursor)
        .filter(|c| c.kind() == "parameter")
        .map(|p| {
            let name = p
                .child_by_field_name("name")
                .map(|n| clean_ident(&source[n.byte_range()]))
                .unwrap_or_default();
            let ty = p
                .child_by_field_name("type")
                .map(|t| {
                    source[t.byte_range()]
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_else(|| "_".to_string());
            Parameter {
                name,
                ty,
                mode: passing_mode(p, source),
            }
        })
        .collect()
}

pub(super) fn passing_mode(node: Node<'_>, source: &str) -> Option<&'static str> {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if matches!(child.kind(), "modifier" | "ref" | "out" | "in") {
            match &source[child.byte_range()] {
                "ref" => return Some("ref"),
                "out" => return Some("out"),
                "in" => return Some("in"),
                _ => {}
            }
        }
    }
    None
}

pub(super) fn type_with_arity(name: String, node: Node<'_>) -> String {
    match callable_type_arity(node) {
        0 => name,
        arity => format!("{name}<{arity}>"),
    }
}
