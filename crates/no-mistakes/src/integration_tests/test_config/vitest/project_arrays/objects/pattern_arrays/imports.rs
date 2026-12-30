use super::super::super::{
    import_bindings, root_spreads, shared, top_level_function_bodies, Ctx, ImportBinding,
};
use super::super::setup_imports::exported_setup_expression;
use super::static_objects::{static_pattern_object, static_property_expression};
use super::{resolve_pattern_expr, sources, Patterns};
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
) -> Result<Option<Patterns>> {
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
) -> Result<Option<Patterns>> {
    let reassigned = shared::reassigned_program_names(program);
    let mut bindings = shared::top_level_object_bindings(program);
    let direct_reassigned = reassigned.contains(target.exported)
        && exported_setup_expression(program, &bindings, target.exported).is_some();
    if direct_reassigned {
        return Ok(changed_patterns(None, target.name));
    }
    bindings.retain(|name, _| !reassigned.contains(name));
    let mut local_seen = BTreeSet::new();
    let mut object_seen = BTreeSet::new();
    let mut ctx = Ctx {
        project_base: parent.project_base.clone(),
        test_scope: parent.test_scope,
        source,
        bindings: bindings.clone(),
        module: None,
        functions: top_level_function_bodies(program),
        imports: import_bindings(program),
        resolver: parent.resolver,
        path,
        seen: parent.seen,
        local_seen: &mut local_seen,
        object_seen: &mut object_seen,
        reassigned,
    };
    if let Some(exported) = exported_setup_expression(program, &bindings, target.exported) {
        let mut expression = exported;
        if let Some(member_name) = target.member {
            let mut seen = BTreeSet::new();
            let Some(object) =
                static_pattern_object(expression, &bindings, &ctx.reassigned, &mut seen)
            else {
                return Ok(None);
            };
            let Some(prop) =
                static_property_expression(object, member_name, &bindings, &ctx.reassigned)
            else {
                return Ok(None);
            };
            expression = prop;
        }
        let changed =
            sources::changed_in_module(program, exported, target.member, expression, &ctx);
        let mut read = resolve_pattern_expr(expression, &mut ctx, target.name, target.in_spread)?;
        if changed && target.name == "include" {
            let names = sources::list_names(exported, target.member, expression, &ctx);
            super::super::super::config_module::extend_literals(
                &program.body,
                &names,
                &mut read.get_or_insert_default().values,
                source,
            );
        }
        return Ok(if changed {
            changed_patterns(read, target.name)
        } else {
            read
        });
    }
    if let Some(reexport) = root_spreads::sourced_reexport(program, target.exported)
        .or_else(|| root_spreads::imported_reexport(program, target.exported))
    {
        return reexported_pattern(program, &reexport, target, &mut ctx);
    }
    for star_source in root_spreads::star_barrel_sources(program) {
        let binding = ImportBinding {
            source: star_source.to_string(),
            imported: target.exported.to_string(),
        };
        if let Some(values) = reexported_pattern(program, &binding, target, &mut ctx)? {
            return Ok(Some(values));
        }
    }
    Ok(None)
}

/// Reads a list that a module only passes on. The module can change it before that.
fn reexported_pattern<'a>(
    program: &Program<'a>,
    list: &ImportBinding,
    target: ExportedPatternTarget<'_>,
    ctx: &mut Ctx<'a, '_>,
) -> Result<Option<Patterns>> {
    let changed = sources::changed_import(program, list, ctx);
    let mut read =
        resolve_imported_pattern(list, target.member, ctx, target.name, target.in_spread)?;
    if changed && target.name == "include" {
        super::super::super::config_module::extend_literals(
            &program.body,
            &sources::import_names(&ctx.imports, list),
            &mut read.get_or_insert_default().values,
            ctx.source,
        );
    }
    Ok(if changed {
        changed_patterns(read, target.name)
    } else {
        read
    })
}

/// The first value of a changed list proves no exclusion, because the change can remove a
/// pattern. An unread exclusion is not reported, but a changed one is.
fn changed_patterns(read: Option<Patterns>, name: &str) -> Option<Patterns> {
    let read = if name == "exclude" {
        Some(Patterns::default())
    } else {
        read
    };
    read.map(|patterns| Patterns {
        changed: true,
        ..patterns
    })
}
