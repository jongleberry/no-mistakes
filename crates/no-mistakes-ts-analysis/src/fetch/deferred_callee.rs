//! Calls that wrap a function and do not run it while the module loads.
//! Helper ownership names the export only for these. Any other call keeps
//! the whole file, so a plan keeps a test that still sends the request.

use oxc_ast::ast::{
    Argument, BindingPattern, Declaration, Expression, Function, ImportDeclaration,
    ImportDeclarationSpecifier, ImportOrExportKind, ModuleExportName, Program, Statement,
    VariableDeclaration, VariableDeclarator,
};
use rustc_hash::FxHashSet;

use crate::fetch::deferred_body::{function_defers, value_defers};
use crate::fetch::visitor_state::FetchVisitor;

impl<'a> FetchVisitor<'a> {
    /// Reads deferring callees before the walk. Function declarations are
    /// visible wherever they sit in the file. Skipped unless helper ownership
    /// is on, so deferring wrappers never change the names `fetches` reports.
    pub(crate) fn prepare_deferred_callees(&mut self, program: &Program<'a>) {
        if !self.helpers_only {
            return;
        }
        collect(
            program,
            &mut self.deferring_names,
            &mut self.react_cache_objects,
        );
    }

    pub(crate) fn note_owned_binding(&mut self, decl: &VariableDeclarator<'a>) {
        let BindingPattern::BindingIdentifier(id) = &decl.id else {
            return;
        };
        let Some(init) = decl.init.as_ref() else {
            return;
        };
        let inner = init.get_inner_expression();
        let owns = function_expr(init)
            || (self.helpers_only
                && (function_expr(inner)
                    || call_defers(inner, &self.deferring_names, &self.react_cache_objects)));
        if owns {
            self.pending_var_name = Some(id.name.to_string());
            self.pending_var_symbol = id.symbol_id.get();
        }
    }
}

fn collect(program: &Program<'_>, names: &mut FxHashSet<String>, objects: &mut FxHashSet<String>) {
    for stmt in &program.body {
        match stmt {
            Statement::ImportDeclaration(import) => note_import(import, names, objects),
            Statement::FunctionDeclaration(func) => note_function(func, names),
            Statement::VariableDeclaration(decl) => note_variables(decl, names),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(func) => note_function(func, names),
                Declaration::VariableDeclaration(decl) => note_variables(decl, names),
                _ => {}
            },
            _ => {}
        }
    }
}

fn note_import(
    import: &ImportDeclaration<'_>,
    names: &mut FxHashSet<String>,
    objects: &mut FxHashSet<String>,
) {
    if import.import_kind == ImportOrExportKind::Type {
        return;
    }
    let source = import.source.value.as_str();
    let Some(specifiers) = &import.specifiers else {
        return;
    };
    for specifier in specifiers {
        match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(spec) => {
                if spec.import_kind == ImportOrExportKind::Type {
                    continue;
                }
                let imported = export_name(&spec.imported);
                let local = spec.local.name.as_str();
                if (source == Some("react") && imported == Some("cache"))
                    || (source == Some("next/cache") && imported == Some("unstable_cache"))
                {
                    names.insert(local.to_string());
                }
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) if source == Some("react") => {
                objects.insert(spec.local.name.to_string());
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec)
                if source == Some("react") =>
            {
                objects.insert(spec.local.name.to_string());
            }
            _ => {}
        }
    }
}

fn export_name<'a>(name: &'a ModuleExportName<'a>) -> Option<&'a str> {
    match name {
        ModuleExportName::IdentifierName(name) => Some(name.name.as_str()),
        ModuleExportName::IdentifierReference(name) => Some(name.name.as_str()),
        ModuleExportName::StringLiteral(name) => name.value.as_str(),
    }
}

fn note_function(func: &Function<'_>, names: &mut FxHashSet<String>) {
    let Some(id) = &func.id else {
        return;
    };
    if function_defers(&func.params, func.body.as_deref()) {
        names.insert(id.name.to_string());
    }
}

fn note_variables(decl: &VariableDeclaration<'_>, names: &mut FxHashSet<String>) {
    for declarator in &decl.declarations {
        let BindingPattern::BindingIdentifier(id) = &declarator.id else {
            continue;
        };
        let Some(init) = &declarator.init else {
            continue;
        };
        if value_defers(init) {
            names.insert(id.name.to_string());
        }
    }
}

fn function_expr(expr: &Expression<'_>) -> bool {
    matches!(
        expr,
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
    )
}

fn call_defers(
    expr: &Expression<'_>,
    names: &FxHashSet<String>,
    react_objects: &FxHashSet<String>,
) -> bool {
    let Expression::CallExpression(call) = expr else {
        return false;
    };
    if call.optional {
        return false;
    }
    let known = match call.callee.get_inner_expression() {
        Expression::Identifier(id) => names.contains(id.name.as_str()),
        Expression::StaticMemberExpression(member) => {
            !member.optional
                && member.property.name == "cache"
                && matches!(
                    member.object.get_inner_expression(),
                    Expression::Identifier(id) if react_objects.contains(id.name.as_str())
                )
        }
        _ => false,
    };
    known
        && call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .is_some_and(|arg| function_expr(arg.get_inner_expression()))
}
