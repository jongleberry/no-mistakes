use super::super::{bindings::Runner, Collector};
use super::combinations::Configs;
use super::unread::Unread;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentTarget, ExportDefaultDeclarationKind, Expression, Function, Program, Statement,
};
use oxc_span::Span;
use oxc_syntax::operator::AssignmentOperator;

/// What a config file exports.
pub(super) enum Export<'ast> {
    Value(&'ast Expression<'ast>),
    /// `export default function ({ mode }) { ... }`, which is a declaration.
    Callback(&'ast Function<'ast>),
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn config_export(&self, program: &'ast Program<'ast>) -> Option<Export<'ast>> {
        program
            .body
            .iter()
            .rev()
            .find_map(|statement| match statement {
                Statement::ExportDefaultDeclaration(export) => match &export.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                        Some(Export::Callback(function))
                    }
                    declaration => declaration.as_expression().map(Export::Value),
                },
                Statement::ExpressionStatement(statement) => self
                    .commonjs_export(&statement.expression)
                    .map(Export::Value),
                _ => None,
            })
    }

    pub(super) fn exported_configs(
        &self,
        export: Option<&Export<'ast>>,
        runner: Runner,
    ) -> Configs<'ast> {
        match export {
            Some(Export::Value(expression)) => self.configs(expression, runner),
            Some(Export::Callback(function)) if runner == Runner::Vitest => {
                self.returned_configs(function.body.as_deref(), runner)
            }
            Some(Export::Callback(function)) => Configs::unread_part(Unread::at(function.span)),
            None => Configs::unread_part(Unread::at(Span::default())),
        }
    }

    fn commonjs_export(
        &self,
        expression: &'ast Expression<'ast>,
    ) -> Option<&'ast Expression<'ast>> {
        let Expression::AssignmentExpression(assignment) = unwrap_ts_wrappers(expression) else {
            return None;
        };
        let AssignmentTarget::StaticMemberExpression(member) = &assignment.left else {
            return None;
        };
        let Expression::Identifier(module) = unwrap_ts_wrappers(&member.object) else {
            return None;
        };
        (assignment.operator == AssignmentOperator::Assign
            && member.property.name == "exports"
            && module.name == "module"
            && self.bindings.symbol(module).is_none())
        .then_some(&assignment.right)
    }
}
