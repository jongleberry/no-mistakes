use crate::ast::module_export_name;
use crate::integration_tests::test_config::shared;
use crate::integration_tests::test_config::shared_project_arrays::written_binding_names;
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression, ObjectExpression,
    Program, Statement,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn collect_bindings<'a>(
    program: &'a Program<'a>,
) -> (BTreeMap<String, &'a Expression<'a>>, BTreeSet<String>) {
    let mut initial = BTreeMap::new();
    let mut duplicates = BTreeSet::new();
    for statement in &program.body {
        let declaration = match statement {
            Statement::VariableDeclaration(decl) => Some(decl),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(decl) => Some(decl),
                _ => None,
            },
            _ => None,
        };
        let Some(declaration) = declaration else {
            continue;
        };
        for declarator in &declaration.declarations {
            let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                continue;
            };
            let name = id.name.to_string();
            let Some(init) = &declarator.init else {
                duplicates.insert(name);
                continue;
            };
            if initial.insert(name.clone(), init).is_some() {
                duplicates.insert(name);
            }
        }
    }
    let mut written = written_binding_names(program, &initial);
    written.extend(duplicates);
    let mut bindings = initial;
    bindings.retain(|name, _| !written.contains(name));
    (bindings, written)
}

pub(super) fn default_export_object<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    unwrap_calls: bool,
) -> Option<&'a ObjectExpression<'a>> {
    if unwrap_calls {
        if let Some(object) = shared::default_export_object(program, bindings) {
            return Some(object);
        }
    } else {
        for statement in &program.body {
            if let Statement::ExportDefaultDeclaration(export) = statement {
                return plain_default_object(&export.declaration, bindings);
            }
        }
    }
    for statement in &program.body {
        let Statement::ExportNamedDeclaration(export) = statement else {
            continue;
        };
        if export.export_kind.is_type() {
            continue;
        }
        for spec in &export.specifiers {
            if spec.export_kind.is_type() || module_export_name(&spec.exported) != "default" {
                continue;
            }
            let local = module_export_name(&spec.local);
            let expr = bindings.get(local.as_ref())?;
            let mut seen = BTreeSet::new();
            return if unwrap_calls {
                shared::expression_config_object(expr, bindings, &mut seen)
            } else {
                shared::plain_config_object(expr, bindings, &mut seen)
            };
        }
    }
    None
}

fn plain_default_object<'a>(
    export: &'a ExportDefaultDeclarationKind<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<&'a ObjectExpression<'a>> {
    let mut seen = BTreeSet::new();
    match export {
        ExportDefaultDeclarationKind::ObjectExpression(object) => Some(object),
        ExportDefaultDeclarationKind::Identifier(id) => bindings
            .get(id.name.as_str())
            .and_then(|expr| shared::plain_config_object(expr, bindings, &mut seen)),
        ExportDefaultDeclarationKind::ParenthesizedExpression(expr) => {
            shared::plain_config_object(&expr.expression, bindings, &mut seen)
        }
        ExportDefaultDeclarationKind::TSAsExpression(expr) => {
            shared::plain_config_object(&expr.expression, bindings, &mut seen)
        }
        ExportDefaultDeclarationKind::TSSatisfiesExpression(expr) => {
            shared::plain_config_object(&expr.expression, bindings, &mut seen)
        }
        ExportDefaultDeclarationKind::TSTypeAssertion(expr) => {
            shared::plain_config_object(&expr.expression, bindings, &mut seen)
        }
        ExportDefaultDeclarationKind::TSNonNullExpression(expr) => {
            shared::plain_config_object(&expr.expression, bindings, &mut seen)
        }
        _ => None,
    }
}
