use super::{workspace_exported_options, Ctx, Options};
use crate::integration_tests::test_config::vitest::project_arrays::function_returns::unresolved_entry;
use crate::integration_tests::test_config::vitest::project_arrays::ImportBinding;
use anyhow::Result;

pub(super) fn imported_workspace_options(
    import: &ImportBinding,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Vec<Options>> {
    let Some(path) = ctx.resolver.resolve(&import.source, ctx.path) else {
        return Ok(vec![unresolved_entry()]);
    };
    if !ctx.seen.insert(path.clone()) {
        return Ok(Vec::new());
    }
    let result = match crate::integration_tests::runner_config::read_request_source(&path) {
        Err(_) => Ok(vec![unresolved_entry()]),
        Ok(source) => crate::integration_tests::runner_config::with_program(
            &path,
            &source,
            |program, source| {
                let mut local_seen = std::collections::BTreeSet::new();
                let mut object_seen = std::collections::BTreeSet::new();
                let mut nested = Ctx {
                    project_base: ctx.project_base.clone(),
                    test_scope: ctx.test_scope,
                    source,
                    bindings: crate::integration_tests::test_config::vitest::shared::top_level_object_bindings(program),
                    module: None,
                    functions: super::super::super::top_level_function_bodies(program),
                    imports: super::super::super::import_bindings(program),
                    resolver: ctx.resolver,
                    path: &path,
                    seen: ctx.seen,
                    local_seen: &mut local_seen,
                    object_seen: &mut object_seen,
                    reassigned: crate::integration_tests::test_config::vitest::shared::reassigned_program_names(program),
                };
                let mut entries =
                    workspace_exported_options(program, &mut nested, &import.imported)?;
                if super::super::super::objects::changes_export(
                    program,
                    &import.imported,
                    None,
                    &nested,
                ) {
                    entries.push(unresolved_entry());
                }
                Ok(entries)
            },
        )?,
    };
    ctx.seen.remove(&path);
    result
}
