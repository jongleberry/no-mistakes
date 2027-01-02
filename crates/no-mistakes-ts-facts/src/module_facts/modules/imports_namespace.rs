use super::{AstKind, Expression, GetSpan, Semantic};
use oxc_syntax::symbol::SymbolId;

/// A Vitest spy selects one member. Keep ordinary namespace consumers
/// conservative unless they explicitly handle spy semantics.
pub(super) fn spy_members(semantic: &Semantic<'_>, symbol: SymbolId) -> Option<Vec<String>> {
    use oxc_ast::ast::Argument;
    let nodes = semantic.nodes();
    let scoping = semantic.scoping();
    let mut keys = Vec::new();
    for reference in scoping.get_resolved_references(symbol) {
        let node = reference.node_id();
        let AstKind::CallExpression(call) = nodes.parent_kind(node) else {
            return None;
        };
        let [object, Argument::StringLiteral(key)] = call.arguments.as_slice() else {
            return None;
        };
        let Expression::StaticMemberExpression(method) = &call.callee else {
            return None;
        };
        let Expression::Identifier(helper) = &method.object else {
            return None;
        };
        let binding = scoping
            .get_reference(helper.reference_id.get()?)
            .symbol_id()?;
        if method.property.name != "spyOn"
            || object.span() != nodes.kind(node).span()
            || !super::mocks::vitest_binding(scoping.symbol_declaration(binding), semantic)
        {
            return None;
        }
        keys.push(crate::ast::js_literal(key).into_owned());
    }
    Some(keys)
}

pub(super) fn runtime_members(
    semantic: &Semantic<'_>,
    symbol: SymbolId,
    calls: &mut Vec<String>,
) -> Option<Vec<String>> {
    members(semantic, symbol, calls, false, None)
}

pub(in crate::module_facts) fn value_members(
    semantic: &Semantic<'_>,
    local: &str,
) -> Option<(Vec<String>, crate::fx::FxHashSet<String>)> {
    let scoping = semantic.scoping();
    let symbol = scoping.get_binding(scoping.root_scope_id(), local.into())?;
    let mut calls = Vec::new();
    let names = members(semantic, symbol, &mut calls, true, None)?;
    Some((names, calls.into_iter().collect()))
}

pub(super) fn import_members(
    semantic: &Semantic<'_>,
    symbol: SymbolId,
    calls: &mut Vec<String>,
    types: &mut Vec<String>,
) -> Option<Vec<String>> {
    let values = members(semantic, symbol, calls, false, Some(types))?;
    types.sort_unstable();
    types.dedup();
    Some(values)
}

fn members(
    semantic: &Semantic<'_>,
    symbol: SymbolId,
    calls: &mut Vec<String>,
    values_only: bool,
    mut types: Option<&mut Vec<String>>,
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
            // Both `ns.Member.Part` and `typeof ns.Member.Part` select Member.
            // A bare `typeof ns` still escapes through the fallback.
            AstKind::TSQualifiedName(value) if !values_only => {
                // A qualified import-equals alias may survive at runtime.
                // Keep the existing unsupported-form fallback for that syntax.
                let parent = nodes
                    .ancestors(member)
                    .find(|node| !matches!(node.kind(), AstKind::TSQualifiedName(_)));
                if matches!(
                    parent.map(|node| node.kind()),
                    Some(AstKind::TSImportEqualsDeclaration(_))
                ) {
                    return None;
                }
                types
                    .as_deref_mut()
                    .unwrap_or(&mut members)
                    .push(value.right.name.to_string());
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
    (values_only || !members.is_empty() || types.is_some_and(|names| !names.is_empty()))
        .then_some(members)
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
