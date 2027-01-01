use super::super::{
    import_bindings, root_spreads, shared, top_level_function_bodies, Ctx, ImportBinding,
};
use super::setup_dependencies;
use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use oxc_ast::ast::{Expression, Program};
use std::collections::BTreeSet;

mod additions;
mod commonjs;
use additions::literal_additions;
mod static_expression;

pub(super) use static_expression::exported_setup_expression;
use static_expression::is_static_setup_expression;

/// Resolve literal setup values exported by an imported helper module. This
/// mirrors imported project parsing while keeping arbitrary code dynamic.
pub(super) fn imported_setup_dependencies(
    import: &ImportBinding,
    field: VitestSetupField,
    parent: &mut Ctx<'_, '_>,
) -> Option<Vec<VitestSetupDependency>> {
    imported_setup_dependencies_inner(import, None, field, parent)
}

pub(super) fn imported_setup_member_dependencies(
    import: &ImportBinding,
    member: &str,
    field: VitestSetupField,
    parent: &mut Ctx<'_, '_>,
) -> Option<Vec<VitestSetupDependency>> {
    imported_setup_dependencies_inner(import, Some(member), field, parent)
}

fn imported_setup_dependencies_inner(
    import: &ImportBinding,
    member: Option<&str>,
    field: VitestSetupField,
    parent: &mut Ctx<'_, '_>,
) -> Option<Vec<VitestSetupDependency>> {
    let candidates = parent
        .resolver
        .resolution_candidates(&import.source, parent.path)
        .into_iter()
        .filter(|path| super::super::super::setup_resolution::is_runtime_module(path))
        .collect::<BTreeSet<_>>();
    let path = parent
        .resolver
        .resolve(&import.source, parent.path)
        .filter(|path| super::super::super::setup_resolution::is_runtime_module(path))?;
    if !parent.seen.insert(path.clone()) {
        return None;
    }
    let result = crate::integration_tests::runner_config::read_request_source(&path)
        .ok()
        .and_then(|source| {
            crate::integration_tests::runner_config::with_program(
                &path,
                &source,
                |program, source| {
                    let bindings = shared::top_level_object_bindings(program);
                    let mut local_seen = BTreeSet::new();
                    let mut object_seen = BTreeSet::new();
                    let mut ctx = Ctx {
                        project_base: parent.project_base.clone(),
                        test_scope: parent.test_scope,
                        source,
                        // `exported_setup_dependencies` needs the bindings to
                        // locate an exported local while nested object parsing
                        // needs an owned map in its context.
                        bindings: bindings.clone(),
                        module: None,
                        functions: top_level_function_bodies(program),
                        imports: import_bindings(program),
                        resolver: parent.resolver,
                        path: &path,
                        seen: parent.seen,
                        local_seen: &mut local_seen,
                        object_seen: &mut object_seen,
                        reassigned:
                            crate::integration_tests::test_config::shared::reassigned_program_names(
                                program,
                            ),
                    };
                    exported_setup_dependencies(
                        program,
                        &bindings,
                        &import.imported,
                        member,
                        field,
                        parent.path,
                        &mut ctx,
                    )
                },
            )
            .ok()
            .flatten()
        });
    parent.seen.remove(&path);
    result.map(|mut dependencies| {
        for dependency in &mut dependencies {
            // The importing config is an ownership trigger even when the
            // literal setup declaration lives in a static helper module.
            dependency.trigger_paths.insert(parent.path.to_path_buf());
            dependency.trigger_paths.insert(path.clone());
            dependency.trigger_paths.extend(candidates.iter().cloned());
        }
        dependencies
    })
}

fn exported_setup_dependencies<'a>(
    program: &'a Program<'a>,
    bindings: &std::collections::BTreeMap<String, &'a Expression<'a>>,
    exported: &str,
    member: Option<&str>,
    field: VitestSetupField,
    config: &std::path::Path,
    ctx: &mut Ctx<'_, '_>,
) -> Option<Vec<VitestSetupDependency>> {
    if let Some(mut expression) = exported_setup_expression(program, bindings, exported) {
        let initial = expression;
        if let Some(member) = member {
            let object = super::expression_object(expression, bindings)?;
            expression = shared::property_expression_deep(object, member, bindings)?;
        }
        if is_static_setup_expression(expression, bindings, &mut BTreeSet::new()) {
            let mut dependencies = setup_dependencies(expression, field, ctx);
            if super::sources::changed_in_module(program, initial, member, expression, ctx) {
                let names = super::sources::list_names(initial, member, expression, ctx);
                add_changed_setups(program, &names, field, config, ctx, &mut dependencies);
            }
            return Some(dependencies);
        }
        return None;
    }
    let explicit = root_spreads::sourced_reexport(program, exported)
        .or_else(|| root_spreads::imported_reexport(program, exported));
    let mut stars = root_spreads::star_barrel_sources(program).map(|source| ImportBinding {
        source: source.to_string(),
        imported: exported.to_string(),
    });
    // Explicit exports take precedence. Whichever route resolves the list,
    // the barrel can also import it locally and append setup files.
    let mut resolve = |import: ImportBinding| {
        let mut dependencies = imported_setup_dependencies_inner(&import, member, field, ctx)?;
        if super::sources::changed_import(program, &import, ctx) {
            let names = super::sources::import_names(&ctx.imports, &import);
            add_changed_setups(program, &names, field, config, ctx, &mut dependencies);
        }
        Some(dependencies)
    };
    match explicit {
        Some(import) => resolve(import),
        None => stars.find_map(resolve),
    }
}

fn add_changed_setups(
    program: &Program<'_>,
    names: &BTreeSet<String>,
    field: VitestSetupField,
    config: &std::path::Path,
    ctx: &Ctx<'_, '_>,
    dependencies: &mut Vec<VitestSetupDependency>,
) {
    crate::integration_tests::runner_config::record_vitest_pattern_gap(config, field.as_str());
    // Only straight-line literal additions prove the entire change. A helper
    // or a second, dynamic write can coexist with a readable push.
    if !literal_additions(program, names, ctx.source) {
        dependencies.push(
            crate::integration_tests::test_config::vitest::modules::declaration(
                field, ctx.path, 1, None,
            ),
        );
    }
    super::super::config_module::for_each_addition(&program.body, names, &mut |value| {
        if shared::optional_string(value, ctx.source).is_some() {
            dependencies.push(super::setup_dependencies::setup_dependency(
                value, field, ctx,
            ));
        }
    });
}
