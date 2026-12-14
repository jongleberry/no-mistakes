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
    let mut bodies = FnMap::new();
    for statement in &program.body {
        let function = match statement {
            Statement::FunctionDeclaration(function) => function,
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(function) => function,
                _ => continue,
            },
            _ => continue,
        };
        let (Some(id), Some(body)) = (&function.id, &function.body) else {
            continue;
        };
        // A later implementation replaces the previous one even when its
        // parameters prevent static recovery. Bodyless overloads do not.
        if require_empty && (!function.params.items.is_empty() || function.params.rest.is_some()) {
            bodies.remove(id.name.as_str());
        } else {
            bodies.insert(id.name.to_string(), body.as_ref());
        }
    }
    bodies
}
