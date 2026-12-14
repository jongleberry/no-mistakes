use super::super::super::{
    import_bindings, root_spreads, shared, top_level_function_bodies, Ctx, ImportBinding,
};
use super::super::expression_object;
use super::super::setup_imports::exported_setup_expression;
use super::resolve_pattern_expr;
use anyhow::Result;
use oxc_ast::ast::Program;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Clone, Copy)]
struct ExportedPatternTarget<'a> {
    exported: &'a str,
    member: Option<&'a str>,
    name: &'a str,
    in_spread: bool,
}

pub(super) fn resolve_imported_pattern(
    import: &ImportBinding,
    member: Option<&str>,
    parent: &mut Ctx<'_, '_>,
    name: &str,
    in_spread: bool,
) -> Result<Option<Vec<String>>> {
    let Some(path) = parent.resolver.resolve(&import.source, parent.path) else {
        return Ok(None);
    };
    if !parent.seen.insert(path.clone()) {
        return Ok(None);
    }
    let target = ExportedPatternTarget {
        exported: &import.imported,
        member,
        name,
        in_spread,
    };
    let result = match crate::integration_tests::runner_config::read_request_source(&path) {
        Err(_) => Ok(None),
        Ok(source) => crate::integration_tests::runner_config::with_program(
            &path,
            &source,
            |program, source| exported_pattern_expr(program, source, &path, target, parent),
        )
        .unwrap_or(Ok(None)),
    };
    parent.seen.remove(&path);
    result
}

fn exported_pattern_expr(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    target: ExportedPatternTarget<'_>,
    parent: &mut Ctx<'_, '_>,
) -> Result<Option<Vec<String>>> {
    let bindings = shared::top_level_object_bindings(program);
    let mut local_seen = BTreeSet::new();
    let mut object_seen = BTreeSet::new();
    let mut ctx = Ctx {
        is_test_object: parent.is_test_object,
        source,
        bindings: bindings.clone(),
        functions: top_level_function_bodies(program),
        imports: import_bindings(program),
        resolver: parent.resolver,
        path,
        seen: parent.seen,
        local_seen: &mut local_seen,
        object_seen: &mut object_seen,
    };
    if let Some(mut expression) = exported_setup_expression(program, &bindings, target.exported) {
        if let Some(member_name) = target.member {
            let Some(object) = expression_object(expression, &bindings) else {
                return Ok(None);
            };
            let Some(prop) = shared::property_expression_deep(object, member_name, &bindings)
            else {
                return Ok(None);
            };
            expression = prop;
        }
        return resolve_pattern_expr(expression, &mut ctx, target.name, target.in_spread);
    }
    if let Some(reexport) = root_spreads::sourced_reexport(program, target.exported)
        .or_else(|| root_spreads::imported_reexport(program, target.exported))
    {
        return resolve_imported_pattern(
            &reexport,
            target.member,
            &mut ctx,
            target.name,
            target.in_spread,
        );
    }
    for star_source in root_spreads::star_barrel_sources(program) {
        let binding = ImportBinding {
            source: star_source.to_string(),
            imported: target.exported.to_string(),
        };
        if let Some(values) = resolve_imported_pattern(
            &binding,
            target.member,
            &mut ctx,
            target.name,
            target.in_spread,
        )? {
            return Ok(Some(values));
        }
    }
    Ok(None)
}
