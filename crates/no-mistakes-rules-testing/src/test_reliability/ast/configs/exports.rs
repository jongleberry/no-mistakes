use super::super::{bindings::Runner, Collector};
use super::changes::WriteEffect;
use super::combinations::Configs;
use super::functions::LocalFunction;
use super::project_list::ProjectList;
use super::unread::{Place, Unread};
use crate::test_reliability::Position;
use no_mistakes_ts_facts::ast::module_export_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentTarget, ExportDefaultDeclarationKind, ExportSpecifier, Expression,
    IdentifierReference, ModuleExportName, Program, Statement,
};
use oxc_span::Span;
use oxc_syntax::operator::AssignmentOperator;

/// What a config file exports.
pub(super) enum Export<'ast> {
    Value(&'ast Expression<'ast>),
    /// `config` in `export { config as default }`.
    Name(&'ast IdentifierReference<'ast>),
    /// `export default function ({ mode }) { ... }`, which is a declaration.
    Callback(LocalFunction<'ast>),
    /// `export { default } from "./base"`.
    Module(Unread<'ast>),
    /// `module.exports = ...` with the assignment span.
    CommonJs(Span, &'ast Expression<'ast>),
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
                        Some(Export::Callback(LocalFunction::Function(function)))
                    }
                    declaration => declaration.as_expression().map(Export::Value),
                },
                Statement::TSExportAssignment(export) => Some(Export::Value(&export.expression)),
                Statement::ExportNamedDeclaration(export) => {
                    let specifier = default_specifier(&export.specifiers)?;
                    match &specifier.local {
                        ModuleExportName::IdentifierReference(name) => Some(Export::Name(name)),
                        _ => None,
                    }
                }
                Statement::ExportFromDeclaration(export) => {
                    let specifier = default_specifier(&export.specifiers)?;
                    let place = Place::Module(&export.source, &specifier.local);
                    Some(Export::Module(Unread::new(specifier.span, place)))
                }
                Statement::ExpressionStatement(statement) => self
                    .commonjs_export(&statement.expression)
                    .map(|(span, expr)| Export::CommonJs(span, expr)),
                _ => None,
            })
    }

    pub(super) fn exported_configs(
        &self,
        export: Option<&Export<'ast>>,
        runner: Runner,
    ) -> Configs<'ast> {
        self.with_post_writes(|| self.read_exported_configs(export, runner))
    }

    fn read_exported_configs(
        &self,
        export: Option<&Export<'ast>>,
        runner: Runner,
    ) -> Configs<'ast> {
        match export {
            Some(Export::Value(expression)) => self.configs(expression, runner),
            Some(Export::CommonJs(export_span, expression)) => {
                let configs = self.configs(expression, runner);
                let resolved = self.resolve_const(expression);
                let plain_prim = self.is_plain_primitive_expr(resolved, 0);
                let writes = self.commonjs_export_writes(*export_span, resolved, plain_prim);
                match writes
                    .iter()
                    .map(|write| write.span)
                    .min_by_key(|s| s.start)
                {
                    Some(span)
                        if writes.iter().any(|write| {
                            matches!(write.effect, WriteEffect::Opaque | WriteEffect::ArraySpread)
                        }) =>
                    {
                        Configs::unread_part(Unread::at(span))
                    }
                    Some(span) => {
                        let mut invalidated = Vec::new();
                        let mut guarded = Vec::new();
                        for write in &writes {
                            match write.effect {
                                WriteEffect::Invalidates(prop) => invalidated.push(prop),
                                WriteEffect::GuardedInvalidates(prop, choice) => {
                                    guarded.push((prop, choice));
                                }
                                WriteEffect::Opaque
                                | WriteEffect::ArraySpread
                                | WriteEffect::NarrowOther => {}
                            }
                        }
                        configs.changed(span, &invalidated, &guarded)
                    }
                    None => configs,
                }
            }
            Some(Export::Name(name)) => self
                .constant_configs(name, runner)
                .or_else(|| {
                    let function = self.named_function(name)?;
                    Some(self.callback_configs(function, runner))
                })
                .unwrap_or_else(|| Configs::unread_part(Unread::new(name.span, Place::Name(name)))),
            Some(Export::Callback(function)) => self.callback_configs(*function, runner),
            Some(Export::Module(unread)) => Configs::unread_part(*unread),
            None => Configs::unread_part(Unread::at(Span::default())),
        }
    }

    /// Only Vite and Vitest call an exported function.
    fn callback_configs(&self, function: LocalFunction<'ast>, runner: Runner) -> Configs<'ast> {
        if runner == Runner::Vitest {
            return self.returned_configs(function, runner);
        }
        Configs::unread_part(Unread::at(function.span()))
    }

    /// The projects of a Vitest workspace file, which exports a list.
    pub(super) fn workspace(&self, export: Option<&Export<'ast>>) -> Option<Vec<Configs<'ast>>> {
        let Some(Export::Value(value) | Export::CommonJs(_, value)) = export else {
            return None;
        };
        let list = match unwrap_ts_wrappers(self.resolve_const(value)) {
            Expression::ArrayExpression(_) => value,
            Expression::CallExpression(call) => {
                let origin = self.origin(&call.callee)?;
                let named = origin.names.last().map(String::as_str) == Some("defineWorkspace");
                (named && origin.module == "vitest/config")
                    .then(|| call.arguments.first()?.as_expression())??
            }
            _ => return None,
        };
        let mut projects = self.with_post_writes(|| ProjectList::read(self, list, Runner::Vitest));
        if let Some(Export::CommonJs(export_span, _)) = export {
            let writes = self.commonjs_export_writes(*export_span, value, false);
            if let Some(span) = writes
                .iter()
                .map(|write| write.span)
                .min_by_key(|s| s.start)
            {
                let unread = Configs::unread_part(Unread::at(span)).standing(Position::Projects);
                if writes
                    .iter()
                    .any(|write| matches!(write.effect, WriteEffect::Opaque))
                {
                    projects = vec![unread];
                } else {
                    projects.push(unread);
                }
            }
        }
        Some(projects)
    }

    pub(super) fn commonjs_export(
        &self,
        expression: &'ast Expression<'ast>,
    ) -> Option<(Span, &'ast Expression<'ast>)> {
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
        .then_some((assignment.span, &assignment.right))
    }
}

fn default_specifier<'ast>(
    specifiers: &'ast [ExportSpecifier<'ast>],
) -> Option<&'ast ExportSpecifier<'ast>> {
    let mut specifiers = specifiers.iter();
    specifiers.find(|specifier| module_export_name(&specifier.exported) == "default")
}
