use super::super::{ArgumentValue, Projector};
use super::ast::{InstancePropertyEvidence, InstancePropertyValue};
use super::InstanceWalk;
use oxc_ast::ast::{
    Argument, BindingPattern, Expression, ObjectExpression, ObjectPropertyKind, PropertyKind,
    VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use oxc_syntax::node::NodeId;
use serde_json::Value;

impl<'a> Projector<'a, '_> {
    pub(super) fn fold_assign_chain(
        &mut self,
        assign_call_id: NodeId,
        ev: &mut InstancePropertyEvidence,
        walk: &mut InstanceWalk,
    ) {
        if !walk.visited.insert(assign_call_id) {
            ev.alias();
            return;
        }
        let AstKind::CallExpression(call) = self.semantic.nodes().kind(assign_call_id) else {
            return;
        };
        self.fold_assign_sources(&call.arguments[1..], ev);
        let (call_span, parent_id) =
            super::ast::non_transparent_parent(self.semantic, assign_call_id);
        if let AstKind::CallExpression(parent) = self.semantic.nodes().kind(parent_id) {
            if super::ast::is_unshadowed_object_assign(self.semantic, &parent.callee)
                && parent
                    .arguments
                    .first()
                    .is_some_and(|arg| arg.span() == call_span)
            {
                self.fold_assign_chain(parent_id, ev, walk);
                return;
            }
            ev.escape();
            return;
        }
        self.absorb_assigned_binding(call_span, parent_id, ev, walk);
    }

    fn absorb_assigned_binding(
        &mut self,
        call_span: oxc_span::Span,
        parent_id: NodeId,
        ev: &mut InstancePropertyEvidence,
        walk: &mut InstanceWalk,
    ) {
        match self.semantic.nodes().kind(parent_id) {
            AstKind::ThrowStatement(_) | AstKind::ExpressionStatement(_) => {}
            AstKind::VariableDeclarator(decl)
                if decl
                    .init
                    .as_ref()
                    .is_some_and(|init| init.span() == call_span) =>
            {
                if stable_const_alias(self.semantic, decl, parent_id) {
                    self.enqueue_binding(decl, parent_id, ev, walk);
                } else {
                    ev.alias();
                }
            }
            AstKind::AssignmentExpression(assign) if assign.right.span() == call_span => {
                ev.alias();
            }
            _ => ev.escape(),
        }
    }

    pub(super) fn fold_assign_sources(
        &mut self,
        sources: &'a [Argument<'a>],
        ev: &mut InstancePropertyEvidence,
    ) {
        for source in sources {
            let Some(entries) = source
                .as_expression()
                .and_then(|expr| self.closed_object_expr(expr, 0))
                .and_then(|object| self.closed_object_delay_entries(object))
            else {
                ev.escape();
                continue;
            };
            for (key, value) in entries {
                ev.record_write(key, value);
            }
        }
    }

    fn closed_object_delay_entries(
        &mut self,
        object: &'a ObjectExpression<'a>,
    ) -> Option<Vec<(String, InstancePropertyValue)>> {
        let mut entries = Vec::with_capacity(object.properties.len());
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return None;
            };
            let key = (property.kind == PropertyKind::Init
                && !property.method
                && !property.key.is_computed())
            .then(|| crate::ast::property_key_name(&property.key))
            .flatten()
            .filter(|k| k != "__proto__" && k.len() <= 128)?;
            entries.push((key.into_owned(), self.classify_delay_value(&property.value)));
        }
        Some(entries)
    }

    pub(super) fn classify_delay_value(&mut self, expr: &Expression<'a>) -> InstancePropertyValue {
        if self.is_absent_or_non_finite(expr, 0) {
            return InstancePropertyValue::AbsentOrNonFinite;
        }
        match self.value(expr, 0) {
            ArgumentValue::Scalar(Value::Number(num))
                if num.as_f64().is_some_and(|n| n.is_finite() && n > 0.0) =>
            {
                InstancePropertyValue::Positive
            }
            ArgumentValue::Unknown => InstancePropertyValue::Positive,
            _ => InstancePropertyValue::Invalid,
        }
    }
}

pub(super) fn has_unordered_use(semantic: &Semantic<'_>, node: NodeId, decl: NodeId) -> bool {
    let nodes = semantic.nodes();
    let per_iteration = matches!(
        nodes.parent_kind(decl),
        AstKind::VariableDeclaration(declaration)
            if matches!(declaration.kind, VariableDeclarationKind::Let | VariableDeclarationKind::Const)
    );
    let decl_span = nodes.kind(decl).span();
    super::ast::nearest_function(semantic, node) != super::ast::nearest_function(semantic, decl)
        || nodes
            .ancestors(node)
            .map(|ancestor| ancestor.kind())
            .take_while(|kind| {
                !matches!(
                    kind,
                    AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
                )
            })
            .filter_map(loop_body)
            .any(|body| !per_iteration || !body.span().contains_inclusive(decl_span))
}

fn loop_body<'a>(kind: AstKind<'a>) -> Option<&'a oxc_ast::ast::Statement<'a>> {
    match kind {
        AstKind::ForStatement(loop_) => Some(&loop_.body),
        AstKind::ForInStatement(loop_) => Some(&loop_.body),
        AstKind::ForOfStatement(loop_) => Some(&loop_.body),
        AstKind::WhileStatement(loop_) => Some(&loop_.body),
        AstKind::DoWhileStatement(loop_) => Some(&loop_.body),
        _ => None,
    }
}

pub(super) fn is_unconditional_assign_initializer(
    semantic: &Semantic<'_>,
    call: NodeId,
    decl_block: Option<NodeId>,
) -> bool {
    let (span, declarator) = super::ast::non_transparent_parent(semantic, call);
    matches!(semantic.nodes().kind(declarator), AstKind::VariableDeclarator(decl)
        if decl.init.as_ref().is_some_and(|init| init.span() == span))
        && decl_block.is_some_and(|block| {
            semantic
                .nodes()
                .ancestors(declarator)
                .nth(1)
                .is_some_and(|node| node.id() == block)
        })
}

fn stable_const_alias(
    semantic: &Semantic<'_>,
    decl: &VariableDeclarator<'_>,
    decl_id: NodeId,
) -> bool {
    let AstKind::VariableDeclaration(parent) = semantic.nodes().parent_kind(decl_id) else {
        return false;
    };
    let BindingPattern::BindingIdentifier(binding) = &decl.id else {
        return false;
    };
    parent.kind == VariableDeclarationKind::Const
        && binding.symbol_id.get().is_some_and(|symbol| {
            !semantic
                .scoping()
                .get_resolved_references(symbol)
                .any(|reference| reference.flags().is_write())
        })
}
