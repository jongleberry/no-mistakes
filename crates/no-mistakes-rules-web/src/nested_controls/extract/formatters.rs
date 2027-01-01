//! Prove synchronous helper calls from their definitions. A return annotation
//! alone cannot certify a cast or an opaque call in the body.

use super::bindings::{module_symbol, symbol};
use super::{Collector, Render};
use oxc_ast::ast::{CallExpression, Declaration, Expression, Statement};
use oxc_ast::AstKind;

impl Collector<'_, '_, '_> {
    pub(super) fn record_formatter(&mut self, statement: &Statement<'_>) {
        let function = match statement {
            Statement::FunctionDeclaration(f) => f,
            Statement::ExportDeclaration(export) => {
                let Declaration::FunctionDeclaration(f) = &export.declaration else {
                    return;
                };
                f
            }
            _ => return,
        };
        let (Some(id), Some(body)) = (&function.id, &function.body) else {
            return;
        };
        let sym = id.symbol_id();
        if !function.r#async
            && !function.generator
            && !self.scoping.symbol_is_mutated(sym)
            && self.scoping.symbol_redeclarations(sym).is_empty()
            && self.scalar_returns(&body.statements)
        {
            self.facts.formatters.insert(id.name.to_string());
        }
    }

    fn scalar_returns(&self, statements: &[Statement<'_>]) -> bool {
        statements.iter().all(|statement| match statement {
            Statement::VariableDeclaration(_) | Statement::ExpressionStatement(_) => true,
            Statement::ReturnStatement(ret) => ret
                .argument
                .as_ref()
                .is_none_or(|expr| self.primitive(expr, None)),
            Statement::TryStatement(attempt) => {
                self.scalar_returns(&attempt.block.body)
                    && attempt
                        .handler
                        .as_ref()
                        .is_none_or(|handler| self.scalar_returns(&handler.body.body))
                    && attempt
                        .finalizer
                        .as_ref()
                        .is_none_or(|block| self.scalar_returns(&block.body))
            }
            _ => false,
        })
    }

    // The helper can have a narrower input contract than its caller.
    // Only forward a direct field of a stable parameter across that boundary.
    fn input_field(&self, expr: &Expression<'_>) -> bool {
        let Expression::StaticMemberExpression(member) = expr else {
            return false;
        };
        let Expression::Identifier(id) = &member.object else {
            return false;
        };
        member.property.name != "children"
            && symbol(self.scoping, id).is_some_and(|sym| {
                !self.scoping.symbol_is_mutated(sym)
                    && self.scoping.symbol_redeclarations(sym).is_empty()
                    && matches!(
                        self.nodes.kind(self.scoping.symbol_declaration(sym)),
                        AstKind::FormalParameter(_)
                    )
                    && self.only_field_reads(sym)
            })
    }

    pub(super) fn formatter(&self, call: &CallExpression<'_>) -> Option<Render> {
        // A JSX argument can contradict a declared scalar input. Do not
        // erase it through a cast, spread, conditional or another call.
        if call.optional
            || !call.arguments.iter().all(|arg| {
                arg.as_expression()
                    .is_some_and(|expr| self.primitive(expr, None) || self.input_field(expr))
            })
        {
            return None;
        }
        let Expression::Identifier(id) = &call.callee else {
            return None;
        };
        let sym = symbol(self.scoping, id)?;
        let target = if self.scoping.symbol_flags(sym).is_const_variable() {
            let AstKind::VariableDeclarator(decl) =
                self.nodes.kind(self.scoping.symbol_declaration(sym))
            else {
                return None;
            };
            if !matches!(decl.id, oxc_ast::ast::BindingPattern::BindingIdentifier(_)) {
                return None;
            }
            let Expression::Identifier(init) = decl.init.as_ref()? else {
                return None;
            };
            init
        } else {
            id
        };
        module_symbol(self.scoping, target)?;
        Some(Render::Formatter(target.name.to_string()))
    }
}
