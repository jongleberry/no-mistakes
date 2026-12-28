//! Module-local evidence for Fastify loader factories and metadata writes.
use super::ServerRouteVisitor;
use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, CallExpression, Expression, Statement};
use std::collections::HashMap;

#[derive(Default)]
pub(in crate::server_routes_extract::extract) struct Runtime {
    factories: HashMap<String, String>,
    aliases: HashMap<String, String>,
    replaced: bool,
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
    pub(super) fn loader_factory(&self, call: &CallExpression<'_>) -> bool {
        let Expression::Identifier(id) = &call.callee else {
            return false;
        };
        !self.const_strings.shadows_module(id.name.as_str())
            && self
                .runtime
                .factories
                .get(id.name.as_str())
                .is_some_and(|name| {
                    self.facts.imports.iter().any(|i| {
                        i.source == "@fastify/autoload"
                            && i.local == *name
                            && i.imported == "default"
                    })
                })
    }

    pub(super) fn reassign(&mut self, expr: &AssignmentExpression<'_>) {
        let AssignmentTarget::AssignmentTargetIdentifier(id) = &expr.left else {
            return;
        };
        if !self.const_strings.module_scope() {
            return;
        }
        let name = id.name.as_str();
        self.runtime.factories.remove(name);
        self.runtime.aliases.remove(name);
        if let Expression::Identifier(target) = &expr.right {
            if expr.operator.is_assign() {
                self.runtime
                    .aliases
                    .insert(name.into(), target.name.to_string());
            }
        }
    }

    pub(super) fn replace_plugin(&mut self) {
        // Replacing the exports object detaches metadata written on the old
        // function. The earlier receiver is no longer evidence of a public path.
        if self.runtime.replaced {
            self.facts.plugin_enabled.insert(None, None);
        }
        self.runtime.replaced = true;
    }

    pub(super) fn metadata_write(
        &mut self,
        object: &Expression<'_>,
        key: Option<&str>,
        expr: &AssignmentExpression<'_>,
    ) {
        let owner = match object {
            Expression::Identifier(id) if id.name == "exports" => None,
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
            if expr.operator.is_assign() {
                self.plugin_option(owner.as_deref(), key, &expr.right);
                return;
            }
            if !matches!(
                key,
                "autoPrefix" | "prefixOverride" | "autoload" | "autoConfig"
            ) {
                return;
            }
        }
        self.facts.plugin_enabled.insert(owner, None);
    }
}
