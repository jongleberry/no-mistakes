use super::super::{import_bindings, objects, ImportBinding};
use crate::integration_tests::test_config::shared_project_arrays;
use oxc_ast::ast::{ObjectExpression, Program};

pub(in crate::integration_tests::test_config::playwright::project_arrays) fn sourced_reexport(
    program: &Program<'_>,
    exported: &str,
) -> Option<ImportBinding> {
    shared_project_arrays::sourced_reexport(program, exported)
}

pub(in crate::integration_tests::test_config::playwright::project_arrays) fn imported_reexport(
    program: &Program<'_>,
    exported: &str,
) -> Option<ImportBinding> {
    shared_project_arrays::imported_reexport(program, exported, &import_bindings(program), false)
}

pub(in crate::integration_tests::test_config::playwright::project_arrays) fn named_export_object<
    'a,
>(
    program: &'a Program<'a>,
    exported: &str,
    bindings: &super::super::ExprMap<'a>,
) -> Option<&'a ObjectExpression<'a>> {
    shared_project_arrays::named_export_object(
        program,
        exported,
        bindings,
        objects::expression_object,
    )
}

pub(super) fn star_reexport_bindings(program: &Program<'_>, exported: &str) -> Vec<ImportBinding> {
    program
        .body
        .iter()
        .filter_map(|statement| {
            let oxc_ast::ast::Statement::ExportAllDeclaration(export) = statement else {
                return None;
            };
            (!export.export_kind.is_type() && export.exported.is_none()).then(|| ImportBinding {
                source: crate::ast::js_literal(&export.source).into_owned(),
                imported: exported.to_string(),
            })
        })
        .collect()
}

// An explicit runtime export shadows star exports even when the value is
// unavailable after filtering writes. A star never supplies a default.
pub(in super::super) fn shadows_star(program: &Program<'_>, name: &str) -> bool {
    use oxc_ast::ast::{Declaration, Statement};
    name == "default"
        || program.body.iter().any(|statement| match statement {
            Statement::ExportNamedDeclaration(export) if !export.export_kind.is_type() => {
                export.specifiers.iter().any(|item| {
                    !item.export_kind.is_type()
                        && crate::ast::module_export_name(&item.exported) == name
                })
            }
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(vars) => vars.declarations.iter().any(|decl| {
                    decl.id
                        .get_binding_identifiers()
                        .iter()
                        .any(|id| id.name == name)
                }),
                Declaration::FunctionDeclaration(func) => {
                    func.id.as_ref().is_some_and(|id| id.name == name)
                }
                Declaration::ClassDeclaration(class) => {
                    class.id.as_ref().is_some_and(|id| id.name == name)
                }
                _ => false,
            },
            _ => false,
        })
}
