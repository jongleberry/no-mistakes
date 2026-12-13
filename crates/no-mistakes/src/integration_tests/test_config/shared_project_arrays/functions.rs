use super::FnMap;
use oxc_ast::ast::{Declaration, Program, Statement};

pub(in crate::integration_tests::test_config) fn top_level_function_bodies<'a>(
    program: &'a Program<'a>,
) -> FnMap<'a> {
    collect(program, false)
}

pub(in crate::integration_tests::test_config) fn parameterless_functions<'a>(
    program: &'a Program<'a>,
) -> FnMap<'a> {
    collect(program, true)
}

fn collect<'a>(program: &'a Program<'a>, require_empty: bool) -> FnMap<'a> {
    program
        .body
        .iter()
        .filter_map(|statement| {
            let function = match statement {
                Statement::FunctionDeclaration(function) => Some(function),
                Statement::ExportDeclaration(export) => match &export.declaration {
                    Declaration::FunctionDeclaration(function) => Some(function),
                    _ => None,
                },
                _ => None,
            };
            let function = function?;
            if require_empty
                && (!function.params.items.is_empty() || function.params.rest.is_some())
            {
                return None;
            }
            Some((
                function.id.as_ref()?.name.to_string(),
                function.body.as_ref()?.as_ref(),
            ))
        })
        .collect()
}
