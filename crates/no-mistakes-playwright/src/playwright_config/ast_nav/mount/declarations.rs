use super::{export_expression, BTreeMap, Expression, Program, Statement};
use crate::playwright_config::writes::MountWrites;
use oxc_ast::ast::{Declaration, ExportDefaultDeclarationKind, Function};

pub(super) fn find<'a>(program: &'a Program<'a>, name: Option<&str>) -> Option<&'a Function<'a>> {
    program.body.iter().find_map(|statement| {
        let function = match statement {
            Statement::ExportDefaultDeclaration(export) if name.is_none() => {
                let ExportDefaultDeclarationKind::FunctionDeclaration(function) =
                    &export.declaration
                else {
                    return None;
                };
                return Some(function.as_ref());
            }
            Statement::ExportDeclaration(export) => {
                let Declaration::FunctionDeclaration(function) = &export.declaration else {
                    return None;
                };
                function
            }
            Statement::FunctionDeclaration(function) => function,
            _ => return None,
        };
        (function.id.as_ref()?.name == name?).then_some(function.as_ref())
    })
}

pub(super) fn initial<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
    evidence: &mut Option<u32>,
    declared: impl Fn(Option<&str>, &mut Option<u32>) -> Option<(&'a Expression<'a>, bool)>,
) -> Option<(&'a Expression<'a>, bool)> {
    let named = program.body.iter().find_map(|statement| {
        let Statement::ExportNamedDeclaration(export) = statement else {
            return None;
        };
        export.specifiers.iter().find(|spec| {
            !export.export_kind.is_type()
                && !spec.export_kind.is_type()
                && crate::ast::module_export_name(&spec.exported) == "default"
        })
    });
    if let Some(spec) = named {
        let name = crate::ast::module_export_name(&spec.local);
        if written.contains(name.as_ref()) {
            *evidence = Some(spec.span.start);
            return None;
        }
        bindings
            .get(name.as_ref())
            .map(|&expr| (expr, false))
            .or_else(|| declared(Some(&name), evidence))
    } else {
        export_expression(program)
            .map(|expr| (expr, false))
            .or_else(|| declared(None, evidence))
    }
}
