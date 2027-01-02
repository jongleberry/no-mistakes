//! A callback parameter may denote several arrows. Keep the effects of every
//! arrow, and require the same positional executor proof at every invocation.
use super::{calls, Inputs, Source, Sources};
use crate::embedded::walk::inventory_helpers::{
    ExecutorOrigin, ExecutorSlot, HelperCallee, InventoryEffect, InventoryHelper,
};
use crate::embedded::walk::ScopeVisitor;
use crate::explain_write_rollback::embedded::handle_syntax::is_const;
use oxc_ast::ast::{BindingIdentifier, BindingPattern, Expression};
use oxc_ast::AstKind;
use oxc_span::GetSpan;

pub(super) struct Callback {
    key: u32,
    invocations: Vec<(u32, Source)>,
    parameters: Vec<u32>,
    effects: Vec<InventoryEffect>,
}

impl Inputs {
    pub(super) fn callback(
        &mut self,
        sources: &Sources<'_>,
        name: &BindingIdentifier<'_>,
        args: &[&Expression<'_>],
    ) -> Option<()> {
        let semantic = sources.semantic;
        let mut proof = Callback {
            key: name.span.start,
            invocations: Vec::new(),
            parameters: Vec::new(),
            effects: Vec::new(),
        };
        for arg in args {
            let arrow = match arg {
                Expression::ArrowFunctionExpression(arrow) => arrow,
                Expression::Identifier(id) => {
                    let AstKind::VariableDeclarator(var) = sources.declaration(arg)? else {
                        return None;
                    };
                    let BindingPattern::BindingIdentifier(binding) = &var.id else {
                        return None;
                    };
                    let mut refs = semantic
                        .scoping()
                        .get_resolved_references(binding.symbol_id.get()?);
                    let nodes = semantic.nodes();
                    let declaration = nodes.parent_id(var.node_id.get());
                    if !is_const(semantic, var.node_id.get())
                        || !matches!(
                            nodes.parent_kind(declaration),
                            AstKind::Program(_) | AstKind::BlockStatement(_)
                        )
                        || refs.next()?.node_id() != id.node_id.get()
                        || refs.next().is_some()
                    {
                        return None;
                    }
                    let Expression::ArrowFunctionExpression(arrow) = var.init.as_ref()? else {
                        return None;
                    };
                    arrow
                }
                _ => return None,
            };
            let param = arrow.params.items.first()?;
            let BindingPattern::BindingIdentifier(binding) = &param.pattern else {
                return None;
            };
            if param.initializer.is_some() {
                return None;
            }
            sources.stable(binding)?;
            proof.parameters.push(binding.span.start);
            proof.effects.extend(effects(sources, binding)?);
        }
        for call in calls(sources, name)? {
            let arg = call.arguments.first()?.as_expression()?;
            proof
                .invocations
                .push((call.span.start, sources.source(arg)?));
        }
        self.callbacks.push(proof);
        Some(())
    }

    pub(super) fn install_callbacks(&self, visitor: &mut ScopeVisitor<'_>) {
        for cb in &self.callbacks {
            if !cb
                .invocations
                .iter()
                .all(|(_, source)| source.proven(visitor))
            {
                continue;
            }
            visitor.method_parameters.extend(&cb.parameters);
            if visitor.executor_options.track_transaction_helpers {
                let mut helper = InventoryHelper::default();
                helper.effects.clone_from(&cb.effects);
                visitor.inventory_helpers.scoped.insert(cb.key, helper);
            }
        }
    }
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn link_callbacks(&mut self) {
        let Some(inputs) = &self.inputs else { return };
        if inputs.callbacks.is_empty() {
            return;
        }
        let mut links = crate::fx::FxHashMap::default();
        for cb in &inputs.callbacks {
            if self.inventory_helpers.scoped.contains_key(&cb.key) {
                for (start, _) in &cb.invocations {
                    links.insert(*start, cb.key);
                }
            }
        }
        for invocation in &mut self.inventory_helper_invocations {
            if invocation.callee.is_none() && invocation.slot == Some(ExecutorSlot::Positional(0)) {
                invocation.callee = links
                    .get(&invocation.span.0)
                    .copied()
                    .map(HelperCallee::LocalFn);
            }
        }
    }
}

// Only direct calls and plain positional handoffs to imported helpers. Their
// bodies are resolved by the normal inventory projection, including its gaps.
fn effects(sources: &Sources<'_>, binding: &BindingIdentifier<'_>) -> Option<Vec<InventoryEffect>> {
    let semantic = sources.semantic;
    let nodes = semantic.nodes();
    let mut out = Vec::new();
    for reference in semantic
        .scoping()
        .get_resolved_references(binding.symbol_id.get()?)
    {
        let node = reference.node_id();
        let span = nodes.kind(node).span();
        let AstKind::CallExpression(call) = nodes.parent_kind(node) else {
            return None;
        };
        if call.optional || call.arguments.iter().any(|arg| arg.is_spread()) {
            return None;
        }
        let call_span = (call.span.start, call.span.end);
        let origin = ExecutorOrigin::Param(0);
        if call.callee.span() == span {
            out.push(InventoryEffect::DirectSql { origin, call_span });
        } else {
            let AstKind::ImportSpecifier(spec) = sources.declaration(&call.callee)? else {
                return None;
            };
            let index = call.arguments.iter().position(|arg| arg.span() == span)?;
            out.push(InventoryEffect::ForwardCall {
                origin,
                call_span,
                gap: None,
                callee: Some(HelperCallee::Name(spec.local.name.to_string())),
                target_slot: ExecutorSlot::Positional(index),
                passthrough_options: true,
            });
        }
    }
    (!out.is_empty()).then_some(out)
}
