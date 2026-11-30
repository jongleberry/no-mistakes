use super::super::path_origin::member_mutations::member_assignment_target;
use super::{ast, InstancePropertyEvidence, Projector};
use crate::fx::FxHashSet;
use oxc_ast::{ast::*, AstKind};
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};
use oxc_syntax::node::NodeId;
use oxc_syntax::operator::AssignmentOperator;

pub(crate) fn is_call_derived_construct(semantic: &Semantic<'_>, callee: &Expression<'_>) -> bool {
    let mut expr = callee;
    let mut seen = FxHashSet::default();
    loop {
        let Expression::Identifier(id) = expr.get_inner_expression() else {
            return matches!(expr.get_inner_expression(), Expression::CallExpression(_));
        };
        let Some(reference) = id
            .reference_id
            .get()
            .map(|r| semantic.scoping().get_reference(r))
        else {
            return false;
        };
        let Some(symbol) = reference.symbol_id() else {
            return false;
        };
        if !seen.insert(symbol)
            || overwritten_with_builtin_error(semantic, reference.node_id(), symbol)
        {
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

fn overwritten_with_builtin_error(
    semantic: &Semantic<'_>,
    use_id: NodeId,
    symbol: oxc_syntax::symbol::SymbolId,
) -> bool {
    let scoping = semantic.scoping();
    if !scoping.symbol_is_mutated(symbol) {
        return false;
    }
    let nodes = semantic.nodes();
    let declaration = scoping.symbol_declaration(symbol);
    let mut writes = scoping
        .get_resolved_references(symbol)
        .filter(|reference| reference.is_write());
    let Some(write) = writes.next().filter(|_| writes.next().is_none()) else {
        return false;
    };
    let assignment_id = nodes.parent_id(write.node_id());
    let AstKind::AssignmentExpression(assignment) = nodes.kind(assignment_id) else {
        return false;
    };
    let statement = nodes.parent_id(assignment_id);
    let block = nodes.parent_id(statement);
    if assignment.operator != AssignmentOperator::Assign
        || !matches!(
            assignment.left,
            AssignmentTarget::AssignmentTargetIdentifier(_)
        )
        || !matches!(nodes.kind(statement), AstKind::ExpressionStatement(_))
        || !matches!(
            nodes.kind(block),
            AstKind::BlockStatement(_) | AstKind::FunctionBody(_) | AstKind::Program(_)
        )
        || enclosing_block(semantic, use_id) != Some(block)
        || enclosing_block(semantic, declaration) != Some(block)
        || assignment.span.start < nodes.kind(declaration).span().end
        || assignment.span.end > nodes.kind(use_id).span().start
    {
        return false;
    }
    let Expression::Identifier(replacement) = assignment.right.get_inner_expression() else {
        return false;
    };
    matches!(
        replacement.name.as_str(),
        "Error"
            | "TypeError"
            | "RangeError"
            | "ReferenceError"
            | "SyntaxError"
            | "URIError"
            | "EvalError"
            | "AggregateError"
    ) && replacement
        .reference_id
        .get()
        .is_some_and(|id| scoping.get_reference(id).symbol_id().is_none())
}

fn enclosing_block(semantic: &Semantic<'_>, node: NodeId) -> Option<NodeId> {
    semantic
        .nodes()
        .ancestors(node)
        .find(|node| {
            matches!(
                node.kind(),
                AstKind::BlockStatement(_)
                    | AstKind::FunctionBody(_)
                    | AstKind::Program(_)
                    | AstKind::Function(_)
                    | AstKind::ArrowFunctionExpression(_)
            )
        })
        .filter(|node| {
            matches!(
                node.kind(),
                AstKind::BlockStatement(_) | AstKind::FunctionBody(_) | AstKind::Program(_)
            )
        })
        .map(|node| node.id())
}

fn in_exception_handler(semantic: &Semantic<'_>, node: NodeId) -> bool {
    let span = semantic.nodes().kind(node).span();
    semantic.nodes().ancestors(node).any(|ancestor| {
        let AstKind::TryStatement(statement) = ancestor.kind() else {
            return false;
        };
        statement
            .handler
            .as_ref()
            .is_some_and(|handler| handler.span.contains_inclusive(span))
            || statement
                .finalizer
                .as_ref()
                .is_some_and(|block| block.span.contains_inclusive(span))
    })
}

impl Projector<'_, '_> {
    pub(super) fn fold_member_use(
        &mut self,
        member_id: NodeId,
        member_span: Span,
        key: Option<&str>,
        decl_block: Option<NodeId>,
        ev: &mut InstancePropertyEvidence,
    ) {
        match self.semantic.nodes().parent_kind(member_id) {
            AstKind::UpdateExpression(_) => self.invalidate_member(member_id, key, ev),
            AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => {
                self.invalidate_member(member_id, key, ev);
            }
            AstKind::AssignmentExpression(assign) if assign.left.span() == member_span => {
                if assign.operator != AssignmentOperator::Assign
                    || !ast::same_unconditional_block(self.semantic, member_id, decl_block)
                {
                    self.invalidate_member(member_id, key, ev);
                    return;
                }
                match key {
                    Some(key) => {
                        let state = self.classify_delay_value(&assign.right);
                        ev.record_write(key.to_string(), state);
                    }
                    None => self.invalidate_member(member_id, None, ev),
                }
            }
            AstKind::ArrayAssignmentTarget(_)
            | AstKind::AssignmentTargetPropertyProperty(_)
            | AstKind::AssignmentTargetRest(_)
            | AstKind::AssignmentTargetWithDefault(_)
                if member_assignment_target(self.semantic.nodes(), member_id) =>
            {
                self.invalidate_member(member_id, key, ev);
            }
            _ => {}
        }
    }

    pub(super) fn invalidate_member(
        &self,
        member_id: NodeId,
        key: Option<&str>,
        ev: &mut InstancePropertyEvidence,
    ) {
        ev.invalidate_key(key);
        if in_exception_handler(self.semantic, member_id) {
            if let Some(key) = key {
                ev.positive_through_throws.remove(key);
            } else {
                ev.positive_through_throws.clear();
            }
        }
    }
}
