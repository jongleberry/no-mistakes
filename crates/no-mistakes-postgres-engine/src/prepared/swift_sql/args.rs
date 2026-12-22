use super::super::literal_sql::LiteralSql;
use super::exprs::{call_callee, call_suffix, unwrap_expr};
use super::literals::extract_literal;
use super::types::Binding;
use super::types::{annotation_binding, clean_ident, ImportScope, Scope, ScopeEntry, SwiftPgType};
use tree_sitter::Node;

pub(super) fn first_sql_argument(
    call: Node<'_>,
    source: &str,
    imports: &ImportScope,
    scope: &Scope,
) -> Option<LiteralSql> {
    let suffix = call_suffix(call)?;
    let mut cursor = suffix.walk();
    let args = suffix
        .named_children(&mut cursor)
        .find(|child| child.kind() == "value_arguments")?;
    let mut arg_cursor = args.walk();
    let first = args
        .named_children(&mut arg_cursor)
        .find(|child| child.kind() == "value_argument")?;
    if first
        .named_children(&mut first.walk())
        .any(|child| child.kind() == "value_argument_label")
    {
        return None;
    }
    let expr = value_argument_expr(first)?;
    if let Some(Binding::Sql(sql)) = super::exprs::resolve_binding(expr, source, imports, scope) {
        return Some(sql);
    }
    extract_postgres_query_literal(expr, source, imports, scope)
}

fn extract_postgres_query_literal(
    node: Node<'_>,
    source: &str,
    imports: &ImportScope,
    scope: &Scope,
) -> Option<LiteralSql> {
    let node = unwrap_expr(node);
    if node.kind() != "call_expression" {
        return None;
    }
    let callee = call_callee(node)?;
    let raw = source.get(callee.byte_range())?;
    if !matches!(imports.resolve_type(raw), Some(SwiftPgType::Query))
        || scope.contains_key(clean_ident(raw))
    {
        return None;
    }
    let suffix = call_suffix(node)?;
    let mut cursor = suffix.walk();
    let args = suffix
        .named_children(&mut cursor)
        .find(|child| child.kind() == "value_arguments")?;
    let mut arg_cursor = args.walk();
    let arg = args
        .named_children(&mut arg_cursor)
        .find(|child| child.kind() == "value_argument")?;
    let label = arg
        .named_children(&mut arg.walk())
        .find(|child| child.kind() == "value_argument_label")
        .and_then(|node| source.get(node.byte_range()))
        .map(clean_ident);
    if label != Some("unsafeSQL") {
        return None;
    }
    let expr = value_argument_expr(arg)?;
    extract_literal(expr, source)
}

fn value_argument_expr(arg: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = arg.walk();
    let found = arg
        .named_children(&mut cursor)
        .filter(|child| child.kind() != "value_argument_label")
        .last();
    found
}

pub(super) fn bind_parameters(
    node: Node<'_>,
    source: &str,
    imports: &ImportScope,
    scope: &mut Scope,
    next_stamp: &mut impl FnMut() -> u32,
) {
    let mut cursor = node.walk();
    for param in node
        .named_children(&mut cursor)
        .filter(|child| child.kind() == "parameter")
    {
        let mut p_cursor = param.walk();
        let idents: Vec<_> = param
            .named_children(&mut p_cursor)
            .filter(|child| child.kind() == "simple_identifier")
            .collect();
        let Some(name_node) = idents.last() else {
            continue;
        };
        let name = clean_ident(source.get(name_node.byte_range()).unwrap_or_default());
        if name.is_empty() || name == "_" {
            continue;
        }
        let ty = param
            .named_children(&mut param.walk())
            .find(|child| child.kind().contains("type"))
            .and_then(|node| source.get(node.byte_range()));
        let binding = ty.and_then(|raw| annotation_binding(raw, imports));
        scope.remove(name);
        if let Some(binding) = binding {
            scope.insert(
                name.to_owned(),
                ScopeEntry {
                    immutable: false,
                    binding,
                    stamp: next_stamp(),
                    static_type: ty.map(|raw| raw.trim().to_owned()),
                },
            );
        }
    }
}
