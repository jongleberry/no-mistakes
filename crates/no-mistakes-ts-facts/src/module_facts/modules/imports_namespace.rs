use super::{AstKind, Expression, GetSpan, Semantic};
use oxc_syntax::symbol::SymbolId;

pub(super) fn runtime_members(
    semantic: &Semantic<'_>,
    symbol: SymbolId,
    calls: &mut Vec<String>,
) -> Option<Vec<String>> {
    members(semantic, symbol, calls, false)
}

pub(in crate::module_facts) fn value_members(
    semantic: &Semantic<'_>,
    local: &str,
) -> Option<(Vec<String>, crate::fx::FxHashSet<String>)> {
    let scoping = semantic.scoping();
    let symbol = scoping.get_binding(scoping.root_scope_id(), local.into())?;
    let mut calls = Vec::new();
    let names = members(semantic, symbol, &mut calls, true)?;
    Some((names, calls.into_iter().collect()))
}

fn members(
    semantic: &Semantic<'_>,
    symbol: SymbolId,
    calls: &mut Vec<String>,
    values_only: bool,
) -> Option<Vec<String>> {
    let nodes = semantic.nodes();
    let mut members = Vec::new();
    for reference in semantic.scoping().get_resolved_references(symbol) {
        if values_only && (!reference.flags().is_value() || reference.flags().is_value_as_type()) {
            continue;
        }
        if reference.is_write() {
            return None;
        }
        let node = reference.node_id();
        let span = nodes.kind(node).span();
        let member = nodes.parent_id(node);
        let name = match nodes.kind(member) {
            // In `typeof ns.Member.Part` the innermost qualified name selects
            // the export. A bare `typeof ns` still escapes through the fallback.
            AstKind::TSQualifiedName(value) if !values_only => {
                let owner = nodes
                    .ancestor_kinds(member)
                    .find(|kind| !matches!(kind, AstKind::TSQualifiedName(_)));
                if !matches!(owner, Some(AstKind::TSTypeQuery(_))) {
                    return None;
                }
                members.push(value.right.name.to_string());
                continue;
            }
            _ if !values_only && reference.is_type() => return None,
            AstKind::StaticMemberExpression(value) if value.object.span() == span => {
                value.property.name.to_string()
            }
            AstKind::ComputedMemberExpression(value) if value.object.span() == span => {
                let Expression::StringLiteral(key) = &value.expression else {
                    return None;
                };
                crate::ast::js_literal(key).into_owned()
            }
            // `<ns.Name />`, and `<ns.Name.Part />`, whose innermost pair is this one.
            AstKind::JSXMemberExpression(value) if value.object.span() == span => {
                value.property.name.to_string()
            }
            _ => return None,
        };
        if writes_member(nodes, member) {
            return None;
        }
        if receiver_use(nodes, member) {
            calls.push(name.clone());
        }
        members.push(name);
    }
    members.sort_unstable();
    members.dedup();
    (values_only || !members.is_empty()).then_some(members)
}

pub(in crate::module_facts) fn receiver_use(
    nodes: &oxc_semantic::AstNodes<'_>,
    member: oxc_semantic::NodeId,
) -> bool {
    let span = nodes.kind(member).span();
    nodes
        .ancestors(member)
        .find_map(|node| match node.kind() {
            AstKind::ParenthesizedExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSInstantiationExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::ChainExpression(_) => None,
            AstKind::CallExpression(value) => Some(value.callee.span().contains_inclusive(span)),
            AstKind::TaggedTemplateExpression(value) => {
                Some(value.tag.span().contains_inclusive(span))
            }
            _ => Some(false),
        })
        .unwrap_or(false)
}

pub(in crate::module_facts) fn writes_member(
    nodes: &oxc_semantic::AstNodes<'_>,
    member: oxc_semantic::NodeId,
) -> bool {
    match nodes.parent_kind(member) {
        AstKind::AssignmentExpression(value) => value.left.span() == nodes.kind(member).span(),
        AstKind::ForInStatement(value) => value
            .left
            .span()
            .contains_inclusive(nodes.kind(member).span()),
        AstKind::ForOfStatement(value) => value
            .left
            .span()
            .contains_inclusive(nodes.kind(member).span()),
        AstKind::AssignmentTargetPropertyProperty(value) => value
            .binding
            .span()
            .contains_inclusive(nodes.kind(member).span()),
        AstKind::AssignmentTargetWithDefault(value) => value
            .binding
            .span()
            .contains_inclusive(nodes.kind(member).span()),
        AstKind::ArrayAssignmentTarget(_)
        | AstKind::AssignmentTargetRest(_)
        | AstKind::UpdateExpression(_) => true,
        AstKind::UnaryExpression(value) => {
            value.operator == oxc_syntax::operator::UnaryOperator::Delete
        }
        _ => false,
    }
}
