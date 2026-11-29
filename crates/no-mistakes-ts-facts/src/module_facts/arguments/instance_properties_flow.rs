use super::{InstancePropertyEvidence, Projector};
use crate::fx::FxHashSet;
use oxc_ast::{ast::*, AstKind};
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use oxc_syntax::node::NodeId;

pub(crate) fn is_call_derived_construct(semantic: &Semantic<'_>, callee: &Expression<'_>) -> bool {
    let mut expr = callee;
    let mut seen = FxHashSet::default();
    loop {
        let Expression::Identifier(id) = expr.get_inner_expression() else {
            return matches!(expr.get_inner_expression(), Expression::CallExpression(_));
        };
        let Some(symbol) = id
            .reference_id
            .get()
            .and_then(|r| semantic.scoping().get_reference(r).symbol_id())
        else {
            return false;
        };
        if !seen.insert(symbol) || semantic.scoping().symbol_is_mutated(symbol) {
            return false;
        }
        let AstKind::VariableDeclarator(decl) = semantic
            .nodes()
            .kind(semantic.scoping().symbol_declaration(symbol))
        else {
            return false;
        };
        let Some(init) = &decl.init else {
            return false;
        };
        expr = init;
    }
}

pub(super) fn in_finalizer(semantic: &Semantic<'_>, node: NodeId) -> bool {
    let start = semantic.nodes().kind(node).span().start;
    semantic.nodes().ancestors(node).any(|ancestor| {
        matches!(ancestor.kind(), AstKind::TryStatement(statement) if statement.finalizer.as_ref().is_some_and(|block| block.span.start <= start && start < block.span.end))
    })
}

impl Projector<'_, '_> {
    pub(super) fn invalidate_member(
        &self,
        member_id: NodeId,
        key: Option<&str>,
        ev: &mut InstancePropertyEvidence,
    ) {
        ev.invalidate_key(key);
        if in_finalizer(self.semantic, member_id) {
            if let Some(key) = key {
                ev.positive_through_throws.remove(key);
            } else {
                ev.positive_through_throws.clear();
            }
        }
    }
}
