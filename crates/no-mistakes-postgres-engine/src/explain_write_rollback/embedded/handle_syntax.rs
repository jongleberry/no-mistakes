//! Syntax questions about a node and its parent, for candidate handles.
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, MemberExpression};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::GetSpan;
use std::borrow::Cow;

pub(super) const DISPOSE: &str = "[dispose]";

/// The property a computed key names when it is spelled statically.
/// `[Symbol.dispose]` and `[Symbol.asyncDispose]` read as [`DISPOSE`].
fn computed_name(key: &Expression<'_>) -> Option<Cow<'static, str>> {
    match unwrap_ts_wrappers(key) {
        Expression::StringLiteral(literal) => Some(Cow::Owned(
            no_mistakes_ts_facts::ast::js_literal(literal).into_owned(),
        )),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            Some(Cow::Owned(
                no_mistakes_ts_facts::ast::template_literal_text(template, ""),
            ))
        }
        key => {
            let symbol = key.as_member_expression()?;
            let Expression::Identifier(object) = unwrap_ts_wrappers(symbol.object()) else {
                return None;
            };
            let name = no_mistakes_ts_facts::ast::member_property_name(symbol)?;
            (object.name == "Symbol" && matches!(name.as_ref(), "dispose" | "asyncDispose"))
                .then_some(Cow::Borrowed(DISPOSE))
        }
    }
}

/// The property a member expression reads, when it is spelled statically.
pub(super) fn property<'e>(member: &'e MemberExpression<'_>) -> Option<Cow<'e, str>> {
    match member {
        MemberExpression::ComputedMemberExpression(computed) => computed_name(&computed.expression),
        _ => no_mistakes_ts_facts::ast::member_property_name(member),
    }
}

/// The nearest scope that defers or re-enters code: a function, a static block,
/// a class field or the program.
pub(super) fn frame(semantic: &Semantic<'_>, node: NodeId) -> NodeId {
    let nodes = semantic.nodes();
    let mut current = node;
    loop {
        current = nodes.parent_id(current);
        if matches!(
            nodes.kind(current),
            AstKind::Function(_)
                | AstKind::ArrowFunctionExpression(_)
                | AstKind::StaticBlock(_)
                | AstKind::PropertyDefinition(_)
                | AstKind::Program(_)
        ) {
            return current;
        }
    }
}

/// The parent that uses `node`, past type wrappers and parentheses, with the
/// wrapped node it sees.
pub(super) fn parent(semantic: &Semantic<'_>, node: NodeId) -> (NodeId, oxc_span::Span) {
    let nodes = semantic.nodes();
    let mut child = node;
    loop {
        let above = nodes.parent_id(child);
        if !matches!(
            nodes.kind(above),
            AstKind::TSAsExpression(_)
                | AstKind::TSSatisfiesExpression(_)
                | AstKind::TSNonNullExpression(_)
                | AstKind::TSTypeAssertion(_)
                | AstKind::TSInstantiationExpression(_)
                | AstKind::ParenthesizedExpression(_)
                | AstKind::ChainExpression(_)
        ) {
            return (above, nodes.kind(child).span());
        }
        child = above;
    }
}

pub(super) fn is_called(semantic: &Semantic<'_>, node: NodeId) -> bool {
    let (above, span) = parent(semantic, node);
    matches!(semantic.nodes().kind(above), AstKind::CallExpression(call) if call.callee.span() == span)
}

pub(super) fn member_of(semantic: &Semantic<'_>, node: NodeId) -> Option<(NodeId, Option<String>)> {
    let (above, span) = parent(semantic, node);
    let (object, name) = match semantic.nodes().kind(above) {
        AstKind::StaticMemberExpression(member) => {
            (member.object.span(), Some(member.property.name.to_string()))
        }
        AstKind::ComputedMemberExpression(member) => (
            member.object.span(),
            computed_name(&member.expression).map(Cow::into_owned),
        ),
        _ => return None,
    };
    (object == span).then_some((above, name))
}

pub(super) fn is_const(semantic: &Semantic<'_>, declarator: NodeId) -> bool {
    matches!(
        semantic.nodes().parent_kind(declarator),
        AstKind::VariableDeclaration(declaration) if declaration.kind.is_const()
    )
}
