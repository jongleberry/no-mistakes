use super::{
    import_bindings, named_export_object, objects, project_options, shared, sourced_reexport,
    top_level_function_bodies, Ctx, ImportBinding, Options,
};
use crate::playwright::playwright_config::{lookup_skipping, Property};
use anyhow::Result;
use oxc_ast::ast::ObjectExpression;
use std::collections::BTreeSet;
use std::path::Path;

pub(in super::super) trait Profile: Sized {
    fn read(object: &ObjectExpression<'_>, ctx: &mut Ctx<'_, '_>) -> Result<Self>;
    fn namespace(import: &ImportBinding, ctx: &mut Ctx<'_, '_>) -> Result<Option<Self>>;
}

impl Profile for Options {
    fn read(object: &ObjectExpression<'_>, ctx: &mut Ctx<'_, '_>) -> Result<Self> {
        objects::project_object_options(object, ctx)
    }
    fn namespace(import: &ImportBinding, ctx: &mut Ctx<'_, '_>) -> Result<Option<Self>> {
        objects::imported_object_options(import, ctx)
    }
}

impl Profile for Vec<Options> {
    fn read(object: &ObjectExpression<'_>, ctx: &mut Ctx<'_, '_>) -> Result<Self> {
        project_options(object, ctx)
    }
    fn namespace(import: &ImportBinding, ctx: &mut Ctx<'_, '_>) -> Result<Option<Self>> {
        super::imported_project_options(import, ctx.path, ctx)
    }
}

pub(in super::super) fn namespace_member_project_options<T: Profile>(
    member: &oxc_ast::ast::StaticMemberExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<T>> {
    let oxc_ast::ast::Expression::Identifier(object) = &member.object else {
        return Ok(None);
    };
    let Some(import) = ctx.imports.get(object.name.as_str()).cloned() else {
        return local_member_project_options(
            object.name.as_str(),
            member.property.name.as_str(),
            ctx,
        );
    };
    if import.imported != "*" {
        return imported_member_project_options(
            &import,
            member.property.name.as_str(),
            ctx.path,
            ctx,
        )
        .map(Option::flatten);
    }
    T::namespace(
        &ImportBinding {
            source: import.source,
            imported: member.property.name.to_string(),
        },
        ctx,
    )
}

pub(super) fn local_member_project_options<T: Profile>(
    object: &str,
    member: &str,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<T>> {
    let Some(map) = ctx
        .bindings
        .get(object)
        .and_then(|expression| objects::expression_object(expression, &ctx.bindings))
    else {
        return Ok(None);
    };
    map_member(map, member, ctx).map(Option::flatten)
}

fn map_member<T: Profile>(
    map: &ObjectExpression<'_>,
    member: &str,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Option<T>>> {
    let mut missing = BTreeSet::new();
    loop {
        let mut unresolved = None;
        match lookup_skipping(map, &ctx.bindings, member, &missing, &mut unresolved) {
            Property::Absent => return Ok(Some(None)),
            Property::Value(property, _) => {
                let Some(object) = objects::expression_object(&property.value, &ctx.bindings)
                else {
                    return Ok(None);
                };
                return T::read(object, ctx).map(|value| Some(Some(value)));
            }
            Property::Unknown(span) => {
                let import = unresolved.and_then(|id| ctx.imports.get(id)).cloned();
                let Some(import) = import else {
                    return Ok(None);
                };
                if import.imported == "*" {
                    return T::namespace(
                        &ImportBinding {
                            source: import.source,
                            imported: member.to_owned(),
                        },
                        ctx,
                    )
                    .map(|value| value.map(Some));
                }
                // Only a proven absent key permits looking through this spread.
                match imported_member_project_options(&import, member, ctx.path, ctx)? {
                    Some(None) => {
                        missing.insert(span.start);
                    }
                    other => return Ok(other),
                }
            }
            _ => return Ok(None),
        }
    }
}

pub(super) fn imported_member_project_options<T: Profile>(
    import: &ImportBinding,
    member: &str,
    base_path: &Path,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Option<T>>> {
    let Some(path) = ctx.resolver.resolve(&import.source, base_path) else {
        return Ok(None);
    };
    if !ctx.seen.insert(path.clone()) {
        return Ok(None);
    }
    let result =
        crate::integration_tests::test_config::shared_project_arrays::read_imported_program(
            &path,
            |program, source| {
                exported_member_project_options(
                    program,
                    source,
                    &path,
                    ctx,
                    &import.imported,
                    member,
                )
            },
        );
    ctx.seen.remove(&path);
    result
}

fn exported_member_project_options<T: Profile>(
    program: &oxc_ast::ast::Program<'_>,
    source: &str,
    path: &Path,
    parent: &mut Ctx<'_, '_>,
    exported: &str,
    member: &str,
) -> Result<Option<Option<T>>> {
    let mut bindings = shared::top_level_object_bindings(program);
    let reassigned =
        crate::integration_tests::test_config::shared_project_arrays::written_binding_names(
            program, &bindings,
        );
    crate::playwright::playwright_config::exclude_written_profiles(member, program, &mut bindings);
    let object = if exported == "default" {
        shared::default_export_object(program, &bindings)
            .or_else(|| named_export_object(program, exported, &bindings))
    } else {
        named_export_object(program, exported, &bindings)
    };
    let Some(object) = object else {
        if let Some(import) = sourced_reexport(program, exported) {
            return imported_member_project_options(&import, member, path, parent);
        }
        if let Some(import) = super::imported_reexport(program, exported) {
            return imported_member_project_options(&import, member, path, parent);
        }
        return Ok(None);
    };
    let mut local_seen = BTreeSet::new();
    let mut object_seen = BTreeSet::new();
    let mut ctx = Ctx {
        is_test_object: false,
        source,
        bindings,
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
    map_member(object, member, &mut ctx)
}
