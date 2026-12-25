use super::super::{bindings::Runner, Collector};
use super::combinations::Configs;
use super::functions::LocalFunction;
use super::project_list::ProjectList;
use super::unread::{Place, Unread};
use no_mistakes_ts_facts::ast::module_export_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentTarget, ExportDefaultDeclarationKind, ExportSpecifier, Expression, ModuleExportName,
    Program, Statement,
};
use oxc_span::Span;
use oxc_syntax::operator::AssignmentOperator;

/// What a config file exports.
pub(super) enum Export<'ast> {
    Value(&'ast Expression<'ast>),
    /// `export default function ({ mode }) { ... }`, which is a declaration.
    Callback(LocalFunction<'ast>),
    /// An import that is exported again.
    Unread(Unread<'ast>),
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
                    self.named_export(specifier)
                }
                Statement::ExportFromDeclaration(export) => {
                    let specifier = default_specifier(&export.specifiers)?;
                    let place = Place::Module(&export.source, &specifier.local);
                    Some(Export::Unread(Unread::new(specifier.span, place)))
                }
                Statement::ExpressionStatement(statement) => self
                    .commonjs_export(&statement.expression)
                    .map(Export::Value),
                _ => None,
            })
    }

    /// `config` in `export { config as default }`.
    fn named_export(&self, specifier: &'ast ExportSpecifier<'ast>) -> Option<Export<'ast>> {
        let ModuleExportName::IdentifierReference(name) = &specifier.local else {
            return None;
        };
        let value = self.initializer(name).map(Export::Value);
        let function = || self.declared_function(name).map(Export::Callback);
        let unread = || Export::Unread(Unread::new(name.span, Place::Name(name)));
        Some(value.or_else(function).unwrap_or_else(unread))
    }

    pub(super) fn exported_configs(
        &self,
        export: Option<&Export<'ast>>,
        runner: Runner,
    ) -> Configs<'ast> {
        match export {
            Some(Export::Value(expression)) => self.configs(expression, runner),
            Some(Export::Callback(function)) if runner == Runner::Vitest => {
                self.returned_configs(*function, runner)
            }
            Some(Export::Callback(function)) => Configs::unread_part(Unread::at(function.span())),
            Some(Export::Unread(unread)) => Configs::unread_part(*unread),
            None => Configs::unread_part(Unread::at(Span::default())),
        }
    }

    /// The projects of a Vitest workspace file, which exports a list.
    pub(super) fn workspace(&self, export: Option<&Export<'ast>>) -> Option<Vec<Configs<'ast>>> {
        let Some(Export::Value(value)) = export else {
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
        Some(ProjectList::read(self, list, Runner::Vitest))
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

fn default_specifier<'ast>(
    specifiers: &'ast [ExportSpecifier<'ast>],
) -> Option<&'ast ExportSpecifier<'ast>> {
    let mut specifiers = specifiers.iter();
    specifiers.find(|specifier| module_export_name(&specifier.exported) == "default")
}
