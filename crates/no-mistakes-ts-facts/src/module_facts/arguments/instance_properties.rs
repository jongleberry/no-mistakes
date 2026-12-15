use super::{AstKind, BindingPattern, Projector, VariableDeclarator};
use crate::fx::FxHashSet;
use oxc_span::GetSpan;
use oxc_syntax::node::NodeId;
use std::collections::BTreeMap;
#[path = "instance_properties_ast.rs"]
mod ast;
#[path = "instance_properties_flow.rs"]
mod flow;
#[path = "instance_properties_scope.rs"]
mod scope;
#[path = "instance_properties_sources.rs"]
mod sources;

pub use ast::{InstancePropertyEvidence, InstancePropertyValue};
pub(super) use flow::is_call_derived_construct;

#[derive(Default)]
struct InstanceWalk {
    visited: FxHashSet<NodeId>,
    pending: BTreeMap<(u32, usize), (NodeId, bool, NodeId)>,
}

impl<'a> Projector<'a, '_> {
    pub(super) fn collect_instance_properties(
        &mut self,
        call_id: NodeId,
    ) -> Option<InstancePropertyEvidence> {
        let (child_span, parent_id) = ast::non_transparent_parent(self.semantic, call_id);
        match self.semantic.nodes().kind(parent_id) {
            AstKind::ThrowStatement(_) | AstKind::ExpressionStatement(_) => None,
            AstKind::CallExpression(_) => {
                let receives_assign = matches!(
                    self.semantic.nodes().kind(parent_id),
                    AstKind::CallExpression(call)
                        if ast::is_unshadowed_object_assign(self.semantic, &call.callee)
                            && call
                                .arguments
                                .first()
                                .is_some_and(|arg| arg.span() == child_span)
                );
                if receives_assign {
                    let mut ev = InstancePropertyEvidence::default();
                    let mut walk = InstanceWalk::default();
                    self.fold_assign_chain(parent_id, &mut ev, &mut walk);
                    self.fold_pending_uses(&mut ev, &mut walk);
                    (!ev.is_empty()).then_some(ev)
                } else {
                    Some(InstancePropertyEvidence::opaque())
                }
            }
            AstKind::VariableDeclarator(decl)
                if decl.init.as_ref().is_some_and(|i| i.span() == child_span) =>
            {
                self.collect_binding_properties(decl, parent_id)
            }
            _ => Some(InstancePropertyEvidence::opaque()),
        }
    }

    fn collect_binding_properties(
        &mut self,
        decl: &VariableDeclarator<'a>,
        decl_id: NodeId,
    ) -> Option<InstancePropertyEvidence> {
        let mut ev = InstancePropertyEvidence::default();
        let mut walk = InstanceWalk::default();
        self.enqueue_binding(decl, decl_id, &mut ev, &mut walk);
        self.fold_pending_uses(&mut ev, &mut walk);
        (!ev.is_empty()).then_some(ev)
    }

    fn enqueue_binding(
        &mut self,
        decl: &VariableDeclarator<'a>,
        decl_id: NodeId,
        ev: &mut InstancePropertyEvidence,
        walk: &mut InstanceWalk,
    ) {
        if !walk.visited.insert(decl_id) {
            ev.alias();
            return;
        }
        let BindingPattern::BindingIdentifier(binding) = &decl.id else {
            ev.escape();
            return;
        };
        let Some(symbol) = binding.symbol_id.get() else {
            ev.escape();
            return;
        };
        if self.exported.contains(&symbol.index()) {
            ev.escape();
            return;
        }
        for reference in self.semantic.scoping().get_resolved_references(symbol) {
            let id = reference.node_id();
            let offset = self.semantic.nodes().kind(id).span().start;
            if offset < decl.span.end {
                ev.alias();
                continue;
            }
            walk.pending.insert(
                (offset, id.index()),
                (id, reference.flags().is_write(), decl_id),
            );
        }
    }

    fn fold_pending_uses(&mut self, ev: &mut InstancePropertyEvidence, walk: &mut InstanceWalk) {
        while let Some((_, (id, write, decl_id))) = walk.pending.pop_first() {
            if write {
                ev.alias();
            } else {
                self.fold_binding_use(id, decl_id, ev, walk);
            }
        }
    }

    fn fold_binding_use(
        &mut self,
        ref_id: NodeId,
        decl_id: NodeId,
        ev: &mut InstancePropertyEvidence,
        walk: &mut InstanceWalk,
    ) {
        let (child_span, use_id) = ast::non_transparent_parent(self.semantic, ref_id);
        let kind = self.semantic.nodes().kind(use_id);
        if scope::has_unordered_use(self.semantic, ref_id, decl_id) {
            ev.opaque_mutation = true;
            ev.unordered_use = true;
            ev.positive_through_throws.clear();
            if matches!(kind, AstKind::ThrowStatement(_)) {
                ev.throw_count += 1;
            }
            return;
        }
        let decl_block = ast::enclosing_block(self.semantic, decl_id);
        match kind {
            AstKind::ThrowStatement(_) => ev.note_throw(),
            AstKind::StaticMemberExpression(member) if member.object.span() == child_span => {
                self.fold_member_use(
                    use_id,
                    member.span,
                    Some(member.property.name.as_str()),
                    decl_block,
                    ev,
                );
            }
            AstKind::ComputedMemberExpression(member) if member.object.span() == child_span => {
                let key = ast::static_string_expr(&member.expression);
                self.fold_member_use(use_id, member.span, key, decl_block, ev);
            }
            AstKind::CallExpression(call)
                if ast::is_unshadowed_object_assign(self.semantic, &call.callee)
                    && call
                        .arguments
                        .first()
                        .is_some_and(|a| a.span() == child_span) =>
            {
                if ast::same_unconditional_block(self.semantic, use_id, decl_block)
                    || scope::is_unconditional_assign_initializer(self.semantic, use_id, decl_block)
                {
                    self.fold_assign_chain(use_id, ev, walk);
                } else {
                    ev.alias();
                }
            }
            AstKind::VariableDeclarator(decl)
                if decl
                    .init
                    .as_ref()
                    .is_some_and(|init| init.span() == child_span) =>
            {
                ev.alias();
            }
            AstKind::AssignmentExpression(assign) if assign.right.span() == child_span => {
                ev.alias();
            }
            _ => ev.escape(),
        }
    }
}
