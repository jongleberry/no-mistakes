use super::super::spreads::Scope;
use super::super::{factory, shared, JestRawOptions};
use super::eval::EvalEnv;
use super::export::ExportLookup;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared_project_arrays as project_imports;
use oxc_ast::ast::{
    AssignmentTarget, Expression, ObjectExpression, ObjectPropertyKind, Program, Statement,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) fn lookup_default_reexport<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    scope: &Scope<'_>,
) -> ExportLookup<'a> {
    if let Some(reexport) = project_imports::sourced_reexport(program, "default")
        .or_else(|| project_imports::imported_reexport(program, "default", scope.imports(), true))
    {
        if let Some(path) = scope.resolve_specifier(&reexport.source) {
            return ExportLookup::Reexport(path, reexport.imported);
        }
    }
    if let Some(expr) = factory::exported_expression(program) {
        if let Some((path, target_imported)) =
            scope.resolve_local_import_with_bindings(expr, bindings)
        {
            return ExportLookup::Reexport(path, target_imported);
        }
    }
    ExportLookup::NotFound
}

pub(super) fn lookup_named_reexport<'a>(
    program: &'a Program<'a>,
    imported: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    scope: &Scope<'_>,
) -> ExportLookup<'a> {
    if let Some(reexport) = project_imports::sourced_reexport(program, imported)
        .or_else(|| project_imports::imported_reexport(program, imported, scope.imports(), true))
    {
        if let Some(path) = scope.resolve_specifier(&reexport.source) {
            return ExportLookup::Reexport(path, reexport.imported);
        }
    }
    if let Some(expr) = cjs_named_export_expr(program, imported) {
        if let Some((path, target_imported)) =
            scope.resolve_local_import_with_bindings(expr, bindings)
        {
            return ExportLookup::Reexport(path, target_imported);
        }
    }
    if let Some(obj) = cjs_exported_object(program, bindings) {
        for prop in &obj.properties {
            if let ObjectPropertyKind::ObjectProperty(prop) = prop {
                if shared::property_key_name(&prop.key).as_deref() == Some(imported) {
                    if let Some((path, target_imported)) =
                        scope.resolve_local_import_with_bindings(&prop.value, bindings)
                    {
                        return ExportLookup::Reexport(path, target_imported);
                    }
                }
            }
        }
    }
    if let Some(expr) = factory::exported_expression(program) {
        if let Some((path, target_imported)) =
            scope.resolve_local_import_with_bindings(expr, bindings)
        {
            let next_imported = if target_imported == "default" {
                imported.to_string()
            } else {
                target_imported
            };
            return ExportLookup::Reexport(path, next_imported);
        }
    }
    let stars: Vec<PathBuf> = program
        .body
        .iter()
        .filter_map(|statement| {
            let Statement::ExportAllDeclaration(export) = statement else {
                return None;
            };
            if export.exported.is_some() || export.export_kind.is_type() {
                return None;
            }
            scope.resolve_specifier(&crate::ast::js_literal(&export.source))
        })
        .collect();
    if !stars.is_empty() {
        return ExportLookup::StarReexport(stars);
    }
    ExportLookup::NotFound
}

pub(super) fn evaluate_star_reexport(
    sources: Vec<PathBuf>,
    imported: &str,
    call_args: &[&Expression<'_>],
    site: &EvalEnv<'_>,
    candidate: &mut JestRawOptions,
    options: &mut JestRawOptions,
    eval: fn(
        &Path,
        &str,
        &[&Expression<'_>],
        &EvalEnv<'_>,
        bool,
        &mut JestRawOptions,
        &mut JestRawOptions,
    ) -> bool,
) -> bool {
    let mut matched = None;
    for source_path in sources {
        let (mut probe, mut probe_imports) = (JestRawOptions::default(), JestRawOptions::default());
        if eval(
            &source_path,
            imported,
            call_args,
            site,
            false,
            &mut probe,
            &mut probe_imports,
        ) {
            if matched.is_some() {
                return false;
            }
            options.imported_configs.insert(source_path);
            options
                .imported_configs
                .extend(probe_imports.imported_configs);
            matched = Some(probe);
        }
    }
    if let Some(found) = matched {
        *candidate = found;
        true
    } else {
        false
    }
}

pub(super) fn cjs_exported_object<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<&'a ObjectExpression<'a>> {
    let expr = factory::exported_expression(program)?;
    let Expression::ObjectExpression(obj) =
        unwrap_ts_wrappers(shared::expression_value(expr, bindings))
    else {
        return None;
    };
    Some(obj)
}

pub(super) fn cjs_named_export_expr<'a>(
    program: &'a Program<'a>,
    imported: &str,
) -> Option<&'a Expression<'a>> {
    program.body.iter().rev().find_map(|statement| {
        let Statement::ExpressionStatement(stmt) = statement else {
            return None;
        };
        let Expression::AssignmentExpression(assign) = &stmt.expression else {
            return None;
        };
        let AssignmentTarget::StaticMemberExpression(member) = &assign.left else {
            return None;
        };
        if member.property.name != imported {
            return None;
        }
        let is_exports = member.object.is_specific_id("exports")
            || matches!(
                unwrap_ts_wrappers(&member.object),
                Expression::StaticMemberExpression(inner)
                    if inner.object.is_specific_id("module") && inner.property.name == "exports"
            );
        is_exports.then_some(&assign.right)
    })
}
