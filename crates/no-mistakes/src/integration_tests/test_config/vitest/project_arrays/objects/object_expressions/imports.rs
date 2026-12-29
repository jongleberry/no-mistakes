use super::super::super::{
    import_bindings, root_spreads, top_level_function_bodies, ImportBinding,
};
use super::super::exports::{exported_star_options, ProjectBinding};
use super::super::pattern_arrays::sources::add_export_holders;
use super::super::{project_options, Ctx, Options};
use crate::integration_tests::test_config::shared_project_arrays::static_initializer::source::object_expr_has_getter;
use oxc_ast::ast::{Program, Statement};
use std::collections::BTreeSet;
use std::path::Path;

pub(super) fn imported_options_from(
    import: &ImportBinding,
    base_path: &Path,
    ctx: &mut Ctx<'_, '_>,
    from_spread: bool,
) -> anyhow::Result<Option<Options>> {
    Ok(imported_binding(import, base_path, ctx, from_spread)?.map(|binding| binding.options))
}

pub(in crate::integration_tests::test_config::vitest::project_arrays::objects) fn imported_binding(
    import: &ImportBinding,
    base_path: &Path,
    ctx: &mut Ctx<'_, '_>,
    from_spread: bool,
) -> anyhow::Result<Option<ProjectBinding>> {
    let Some(path) = ctx.resolver.resolve(&import.source, base_path) else {
        return Ok(None);
    };
    if !ctx.seen.insert(path.clone()) {
        return Ok(None);
    }
    let result = match crate::integration_tests::runner_config::read_request_source(&path) {
        Err(_) => Ok(None),
        Ok(source) => crate::integration_tests::runner_config::with_program(
            &path,
            &source,
            |program, source| {
                exported_options(
                    program,
                    source,
                    import.imported.as_str(),
                    &path,
                    ctx,
                    from_spread,
                )
            },
        )
        .and_then(|options| options),
    };
    ctx.seen.remove(&path);
    result
}

fn exported_options(
    program: &Program<'_>,
    source: &str,
    exported: &str,
    path: &Path,
    parent: &mut Ctx<'_, '_>,
    from_spread: bool,
) -> anyhow::Result<Option<ProjectBinding>> {
    let bindings = super::super::super::shared::top_level_object_bindings(program);
    let object = if exported == "default" {
        super::super::super::shared::default_export_object(program, &bindings)
            .or_else(|| root_spreads::named_export_object(program, exported, &bindings))
    } else {
        root_spreads::named_export_object(program, exported, &bindings)
    };
    let Some(object) = object else {
        if let Some(import) = root_spreads::sourced_reexport(program, exported)
            .or_else(|| root_spreads::imported_reexport(program, exported))
        {
            let binding = imported_binding(&import, path, parent, from_spread)?;
            return Ok(binding.map(|binding| binding.passed_on(program, &import, path)));
        }
        return exported_star_options(program, exported, path, parent, from_spread);
    };
    let mut local_seen = BTreeSet::new();
    let mut object_seen = BTreeSet::new();
    let mut ctx = Ctx {
        project_base: parent.project_base.clone(),
        test_scope: parent.test_scope,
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
        reassigned: crate::integration_tests::test_config::shared::reassigned_program_names(
            program,
        ),
    };
    let mut options = project_options(object, &mut ctx)?;
    options.incomplete_projects |= from_spread && object_expr_has_getter(object, &ctx.bindings);
    add_export_holders(&mut options, object, None, &ctx);
    Ok(Some(ProjectBinding {
        origin: Some((path.to_path_buf(), local_binding(program, exported))),
        options,
    }))
}

// A local export alias preserves binding identity, but a new variable initialized
// from that binding is distinct even when both resolve to the same object.
fn local_binding(program: &Program<'_>, exported: &str) -> String {
    for statement in &program.body {
        let Statement::ExportNamedDeclaration(export) = statement else {
            continue;
        };
        if !export.export_kind.is_type() {
            for item in &export.specifiers {
                if !item.export_kind.is_type()
                    && crate::ast::module_export_name(&item.exported) == exported
                {
                    return crate::ast::module_export_name(&item.local).into_owned();
                }
            }
        }
    }
    exported.to_owned()
}
