use super::ast_nav::export_value;
use oxc_ast::ast::{Expression, Program, Statement};
use std::collections::BTreeMap;

pub(crate) fn imported_default_line<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    source: &str,
) -> Option<u32> {
    imported_default(program, bindings).map(|start| super::ast_nav::source_line(source, start))
}

fn imported_default<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<u32> {
    let imported = |name: &str| {
        program.body.iter().any(|statement| {
            let Statement::ImportDeclaration(import) = statement else {
                return false;
            };
            import
                .specifiers
                .iter()
                .flatten()
                .any(|spec| spec.local().name == name)
        })
    };
    if let Some((Expression::Identifier(id), _)) = export_value(program, bindings, |_| true) {
        return imported(id.name.as_str()).then_some(id.span.start);
    }
    program.body.iter().find_map(|statement| {
        let (specifiers, sourced) = match statement {
            Statement::ExportNamedDeclaration(decl) if !decl.export_kind.is_type() => {
                (&decl.specifiers, false)
            }
            Statement::ExportFromDeclaration(decl) if !decl.export_kind.is_type() => {
                (&decl.specifiers, true)
            }
            _ => return None,
        };
        specifiers
            .iter()
            .find(|spec| {
                !spec.export_kind.is_type()
                    && crate::ast::module_export_name(&spec.exported) == "default"
                    && (sourced || imported(&crate::ast::module_export_name(&spec.local)))
            })
            .map(|spec| spec.span.start)
    })
}
