use super::{Framework, ServerRouteVisitor};
use crate::server_routes_extract::model::PluginMount;
use crate::text::line_number;
use oxc_ast::ast::{Argument, CallExpression, Expression};

impl ServerRouteVisitor<'_> {
    // Only a direct pass of the receiver preserves the caller's mount.
    pub(super) fn direct_helper(&mut self, call: &CallExpression<'_>) {
        let (Expression::Identifier(helper), Some(Argument::Identifier(arg))) =
            (&call.callee, call.arguments.first())
        else {
            return;
        };
        let name = helper.name.as_str();
        let imported = if self.const_strings.shadows_module(name) {
            let Some(key) = self.const_strings.local_function(name) else {
                return;
            };
            key
        } else if self.facts.plugin_functions.contains_key(name) {
            name.to_owned()
        } else {
            return;
        };
        let parent = self.const_strings.receiver(arg.name.as_str()).to_owned();
        let bound = self
            .facts
            .bindings
            .get(&parent)
            .is_some_and(|b| b.framework == Framework::Fastify);
        if !bound && !self.const_strings.is_receiver(&parent) {
            return;
        }
        self.facts.plugin_mounts.push(PluginMount {
            bound,
            imported,
            wrapper: None,
            wrapper_key: String::new(),
            loader: self.loader(call, &parent),
            source: String::new(),
            parent,
            prefix: Some(String::new()),
            outer: Some(String::new()),
            line: line_number(self.source, call.span.start),
        });
    }
}

impl ServerRouteVisitor<'_> {
    // Propagate evidence back through direct calls. A cycle with no registrations
    // never reaches the work list, regardless of declaration order.
    pub(in crate::server_routes_extract::extract) fn retain_registering_helpers(&mut self) {
        use std::collections::{HashMap, HashSet};
        let f = &mut self.facts;
        let mut callers = HashMap::<&str, Vec<&str>>::new();
        for mount in &f.plugin_mounts {
            if mount.wrapper_key.is_empty() {
                if let Some(key) = f.plugin_functions.get(&mount.imported) {
                    callers.entry(key).or_default().push(&mount.parent);
                }
            }
        }
        if callers.is_empty() {
            return;
        }
        let mut pending: Vec<_> = f
            .routes
            .iter()
            .map(|r| r.binding.as_str())
            .chain(f.plugin_routes.iter().map(|r| r.0.as_str()))
            .chain(f.autoloads.iter().map(|l| l.parent.as_str()))
            .chain(f.register_callbacks.iter().map(|c| c.parent.as_str()))
            .chain(
                f.plugin_mounts
                    .iter()
                    .filter(|m| !m.wrapper_key.is_empty())
                    .map(|m| m.parent.as_str()),
            )
            .collect();
        let mut active = HashSet::new();
        while let Some(key) = pending.pop() {
            if let Some(parents) = callers.remove(key) {
                active.insert(key.to_owned());
                pending.extend(parents);
            }
        }
        f.plugin_mounts.retain(|m| {
            !m.wrapper_key.is_empty()
                || f.plugin_functions
                    .get(&m.imported)
                    .is_some_and(|key| active.contains(key))
        });
    }
}

// Plain assignments pass the same value to each target, regardless of
// intervening locals. Logical and compound assignments do not.
pub(super) struct AssignmentChain<'e, 'a> {
    pub value: &'e Expression<'a>,
    pub writes_exports: bool,
    pub writes_module_exports: bool,
}

pub(super) fn assignment_chain<'e, 'a>(expr: &'e Expression<'a>) -> AssignmentChain<'e, 'a> {
    let mut chain = AssignmentChain {
        value: expr.get_inner_expression(),
        writes_exports: false,
        writes_module_exports: false,
    };
    while let Expression::AssignmentExpression(inner) = chain.value {
        if !inner.operator.is_assign() {
            break;
        }
        chain.writes_exports |= matches!(&inner.left,
            oxc_ast::ast::AssignmentTarget::AssignmentTargetIdentifier(id) if id.name == "exports");
        chain.writes_module_exports |= inner
            .left
            .as_member_expression()
            .is_some_and(|m| m.is_specific_member_access("module", "exports"));
        chain.value = inner.right.get_inner_expression();
    }
    chain
}
