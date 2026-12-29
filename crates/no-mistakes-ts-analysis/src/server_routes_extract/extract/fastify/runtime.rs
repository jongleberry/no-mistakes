//! Module-local evidence for Fastify loader factories and metadata writes.
use super::ServerRouteVisitor;
use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, CallExpression, Expression, Statement};
use std::collections::HashMap;

#[derive(Default, PartialEq, Eq)]
pub(super) enum ExportsBinding {
    #[default]
    Attached,
    Detached,
    Uncertain,
}

#[derive(Default)]
pub(in crate::server_routes_extract::extract) struct Runtime {
    factories: HashMap<String, String>,
    aliases: HashMap<String, String>,
    pub(super) direct_rebindings: std::collections::HashSet<oxc_span::Span>,
    replaced: bool,
    pub(super) exports_binding: ExportsBinding,
    pub(super) multiple_exports: bool,
}

impl Runtime {
    pub(super) fn index_factory(&mut self, statement: &Statement<'_>) {
        let Statement::FunctionDeclaration(function) = statement else {
            return;
        };
        let (Some(name), Some(body)) = (&function.id, &function.body) else {
            return;
        };
        if function.r#async
            || function.generator
            || !function.params.items.is_empty()
            || function.params.rest.is_some()
        {
            return;
        }
        if let [Statement::ReturnStatement(ret)] = &body.statements[..] {
            if let Some(Expression::Identifier(loader)) = &ret.argument {
                self.factories
                    .insert(name.name.to_string(), loader.name.to_string());
            }
        }
    }
}

impl ServerRouteVisitor<'_> {
    // Retain a possible loader after assignment so its directory can be
    // omitted with a warning instead of leaking unmounted local routes.
    pub(super) fn loader_factory(&self, call: &CallExpression<'_>) -> Option<bool> {
        let Expression::Identifier(id) = &call.callee else {
            return None;
        };
        let name = id.name.as_str();
        let loader = self.runtime.factories.get(name)?;
        if self.const_strings.shadows_module(name) {
            return None;
        }
        self.facts
            .imports
            .iter()
            .any(|i| {
                i.source == "@fastify/autoload" && i.local == *loader && i.imported == "default"
            })
            .then(|| self.const_strings.is_handler(name))
    }

    pub(in crate::server_routes_extract::extract) fn reassign(
        &mut self,
        expr: &AssignmentExpression<'_>,
    ) {
        let AssignmentTarget::AssignmentTargetIdentifier(id) = &expr.left else {
            return;
        };
        let name = id.name.as_str();
        // Identifier assignments are applied inside out, so the inner replacement
        // already ran for `exports = module.exports = plugin`.
        if name == "exports" && !self.const_strings.shadows_module(name) {
            let value = expr.right.get_inner_expression();
            let attached = expr.operator.is_assign()
                && (value.is_specific_member_access("module", "exports")
                    || matches!(value, Expression::AssignmentExpression(inner)
                        if inner.operator.is_assign() && inner.left.as_member_expression()
                            .is_some_and(|m| m.is_specific_member_access("module", "exports")))
                    || matches!(value, Expression::Identifier(id)
                        if self.facts.plugin_name.as_deref() == Some(id.name.as_str())));
            let next = if attached {
                ExportsBinding::Attached
            } else {
                ExportsBinding::Detached
            };
            // A branch can change which object receives later writes.
            if self.runtime.direct_rebindings.contains(&expr.span) {
                self.runtime.exports_binding = next;
            } else if self.runtime.exports_binding != next {
                self.runtime.exports_binding = ExportsBinding::Uncertain;
            }
            return;
        }
        if !self.const_strings.module_scope() {
            return;
        }
        // Snapshot the owner at assignment time. Later writes to the
        // intermediate variable must not redirect an existing alias.
        if let Expression::Identifier(target) = &expr.right {
            if expr.operator.is_assign() {
                let target = target.name.as_str();
                let owner = self
                    .runtime
                    .aliases
                    .get(target)
                    .map_or(target, String::as_str)
                    .to_owned();
                self.runtime.aliases.insert(name.into(), owner);
                return;
            }
        }
        self.runtime.aliases.remove(name);
    }

    pub(super) fn replace_plugin(&mut self) {
        // Replacing the exports object detaches metadata written on the old
        // function. The earlier receiver is no longer evidence of a public path.
        for key in ["autoload", "autoPrefix", "prefixOverride", "autoConfig"] {
            self.facts.exports.remove(key);
        }
        self.facts.plugin_prefixes.clear();
        self.facts.plugin_enabled.remove(&None);
        self.runtime.multiple_exports = self.runtime.replaced;
        self.runtime.replaced = true;
    }

    pub(super) fn set_plugin_prefix(
        &mut self,
        owner: Option<&str>,
        name: &str,
        prefix: Option<String>,
    ) {
        let target = match owner {
            Some(name) => self
                .facts
                .plugin_assignments
                .entry(name.to_owned())
                .or_default(),
            None => &mut self.facts.plugin_prefixes,
        };
        target.insert(name.to_owned(), prefix);
    }

    pub(super) fn metadata_write(
        &mut self,
        object: &Expression<'_>,
        key: Option<&str>,
        expr: &AssignmentExpression<'_>,
    ) {
        let mut certain = self.direct_statements.contains(&expr.span);
        let owner = match object {
            Expression::Identifier(id) if id.name == "exports" => {
                match self.runtime.exports_binding {
                    ExportsBinding::Detached => return,
                    ExportsBinding::Uncertain => certain = false,
                    ExportsBinding::Attached => {}
                }
                None
            }
            Expression::Identifier(id) if !self.const_strings.shadows_module(id.name.as_str()) => {
                let local = id.name.as_str();
                Some(
                    self.runtime
                        .aliases
                        .get(local)
                        .map_or(local, String::as_str),
                )
            }
            expr if expr.is_specific_member_access("module", "exports") => None,
            _ => return,
        };
        let owner = owner.map(str::to_owned);
        if let Some(key) = key {
            if expr.operator.is_assign() && certain {
                self.plugin_option(owner.as_deref(), key, &expr.right);
                return;
            }
        }
        // A computed key may change both discovery and any prefix. Each
        // later literal assignment restores only the property it writes.
        if key.is_none() || key == Some("autoload") {
            self.facts.plugin_enabled.insert(owner.clone(), None);
        }
        for property in ["autoPrefix", "prefixOverride", "autoConfig"] {
            if key.is_none() || key == Some(property) {
                self.set_plugin_prefix(owner.as_deref(), property, None);
            }
        }
    }
}
