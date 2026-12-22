use super::literals::unwrap_ast;
use oxc_ast::ast::{CallExpression, Expression, Statement};
#[derive(Default)]
pub(crate) struct Timers {
    bindings: std::sync::Arc<rustc_hash::FxHashMap<u32, u32>>,
    pub(super) positive: rustc_hash::FxHashSet<u32>,
    imports: rustc_hash::FxHashSet<u32>,
}

impl Timers {
    pub(super) fn remember_number(&mut self, id: u32, value: f64) {
        if value.is_finite() && value > 0. {
            self.positive.insert(id);
        }
    }
    pub(super) fn collect(
        program: &oxc_ast::ast::Program<'_>,
        bindings: std::sync::Arc<rustc_hash::FxHashMap<u32, u32>>,
    ) -> Self {
        use oxc_ast::ast::{ImportDeclarationSpecifier, ModuleExportName};
        let mut timers = Self {
            bindings,
            ..Self::default()
        };
        for stmt in &program.body {
            let Statement::ImportDeclaration(decl) = stmt else {
                continue;
            };
            if !matches!(
                decl.source.value.as_str(),
                Some("node:timers/promises" | "timers/promises")
            ) {
                continue;
            }
            for spec in decl.specifiers.iter().flatten() {
                if let ImportDeclarationSpecifier::ImportSpecifier(named) = spec {
                    if matches!(&named.imported, ModuleExportName::IdentifierName(id) if id.name == "setTimeout")
                    {
                        timers.imports.insert(named.local.span.start);
                    }
                }
            }
        }
        timers
    }

    pub(crate) fn declaration(&self, id: &oxc_ast::ast::IdentifierReference<'_>) -> Option<u32> {
        self.bindings.get(&id.span.start).copied()
    }

    pub fn global_undefined(&self, id: &oxc_ast::ast::IdentifierReference<'_>) -> bool {
        id.name == "undefined" && !self.bindings.contains_key(&id.span.start)
    }

    pub(super) fn awaited(&self, expression: &Expression<'_>) -> bool {
        self.timer(expression).is_some()
    }

    // Both the backoff and duration checks must recognize the same timer.
    pub(super) fn timer<'a, 'b>(
        &self,
        expr: &'b Expression<'a>,
    ) -> Option<(&'b CallExpression<'a>, usize)> {
        let Expression::AwaitExpression(wait) = unwrap_ast(expr) else {
            return None;
        };
        match unwrap_ast(&wait.argument) {
            Expression::CallExpression(c) => {
                let id = c.callee.get_identifier_reference()?;
                self.imports
                    .contains(&self.declaration(id)?)
                    .then_some((c, 0))
            }
            Expression::NewExpression(p) if self.global(&p.callee, "Promise") => {
                let Expression::ArrowFunctionExpression(cb) =
                    p.arguments.first()?.as_expression()?
                else {
                    return None;
                };
                let resolve = cb.params.items.first()?.pattern.get_binding_identifier()?;
                let Expression::CallExpression(call) = cb.body.as_expression()? else {
                    return None;
                };
                let arg = call.arguments.first()?.as_expression()?;
                (self.global(&call.callee, "setTimeout")
                    && arg.is_specific_id(resolve.name.as_str()))
                .then_some((call, 1))
            }
            _ => None,
        }
    }
    pub(super) fn global(&self, expr: &Expression<'_>, name: &str) -> bool {
        matches!(expr,Expression::Identifier(id) if id.name==name && self.declaration(id).is_none())
    }
}
