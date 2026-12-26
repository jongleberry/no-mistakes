use super::{helpers::module_export_name, ServerRouteVisitor, VERBS};
use crate::server_routes_extract::model::Framework;
use oxc_ast::ast::{
    Expression, ImportDeclarationSpecifier, ImportOrExportKind, Program, Statement,
};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct HonoState {
    // Calls in a chain share their start, but each closing parenthesis is unique.
    receivers: HashMap<u32, (String, u32)>,
    middleware: HashSet<String>,
}

impl HonoState {
    pub(super) fn receiver(&self, end: u32) -> Option<String> {
        self.receivers.get(&end).map(|(name, _)| name.clone())
    }

    pub(super) fn registration_start(&self, call: &oxc_ast::ast::CallExpression<'_>) -> u32 {
        self.receivers
            .get(&call.span.end)
            .map_or(call.span.start, |(_, start)| *start)
    }

    pub(super) fn collect_factories(&mut self, program: &Program<'_>) {
        for statement in &program.body {
            let Statement::ImportDeclaration(import) = statement else {
                continue;
            };
            if import.import_kind != ImportOrExportKind::Value
                || import.source.value != "hono/factory"
            {
                continue;
            }
            for specifier in import.specifiers.iter().flatten() {
                if let ImportDeclarationSpecifier::ImportSpecifier(spec) = specifier {
                    if spec.import_kind == ImportOrExportKind::Value
                        && module_export_name(&spec.imported) == "createMiddleware"
                    {
                        self.middleware.insert(spec.local.name.to_string());
                    }
                }
            }
        }
    }

    pub(super) fn handler<'a>(&self, init: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
        let Expression::CallExpression(call) = init else {
            return None;
        };
        let Expression::Identifier(id) = &call.callee else {
            return None;
        };
        if !self.middleware.contains(id.name.as_str()) {
            return None;
        }
        call.arguments.first()?.as_expression()
    }
}

impl ServerRouteVisitor<'_> {
    pub(super) fn bind_hono_chain(&mut self, name: &str, mut expr: &Expression<'_>) {
        let mut ends = Vec::new();
        while let Expression::CallExpression(call) = expr {
            let Expression::StaticMemberExpression(member) = &call.callee else {
                return;
            };
            let method = member.property.name.as_str();
            if !VERBS.contains(&method)
                && !matches!(method, "use" | "route" | "on" | "mount" | "basePath")
            {
                return;
            }
            ends.push((call.span.end, member.property.span.start));
            expr = &member.object;
        }
        if ends.is_empty() || !matches!(expr, Expression::NewExpression(_)) {
            return;
        }
        let Some(binding) = self
            .binding_from_expr(expr)
            .filter(|b| b.framework == Framework::Hono)
        else {
            return;
        };
        self.facts.bindings.insert(name.to_owned(), binding);
        for (end, start) in ends {
            self.hono.receivers.insert(end, (name.to_owned(), start));
        }
    }
}
