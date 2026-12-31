use super::super::config_module;
use super::{shared, Ctx, Options};
use crate::integration_tests::test_config::vitest::options::combined_aliases;
use crate::integration_tests::test_config::vitest::Extends;
use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use anyhow::Result;
use no_mistakes_testing_engine::vitest_project_merge::RuntimeAliases;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
mod deadline_inheritance;
mod helpers;
use crate::integration_tests::test_config::vitest::merge::combine_excludes;
use deadline_inheritance::inherit_unresolved_deadlines;
use helpers::{append_setup_dependency, normalize_inherited_root};

pub(super) fn resolve_config_extends(options: &mut Options, ctx: &mut Ctx<'_, '_>) -> Result<()> {
    let Some(Extends::Config(specifier)) = &options.extends else {
        return Ok(());
    };
    let specifier = specifier.clone();
    // Consuming a named setup base also opts out of the enclosing project's
    // defaults. Keep deadline_extends separate for SDK provenance.
    options.extends = Some(Extends::False);
    let candidates = ctx.resolver.resolution_candidates(&specifier, ctx.path);
    let Some(path) = ctx.resolver.resolve(&specifier, ctx.path) else {
        add_unresolved_config_extends(options, specifier, candidates, ctx);
        return Ok(());
    };
    if !ctx.seen.insert(path.clone()) {
        options.conditions.unknown = true;
        options.aliases = RuntimeAliases::Unknown;
        inherit_unresolved_deadlines(options, ctx);
        return Ok(());
    }
    let inherited = match crate::integration_tests::runner_config::read_request_source(&path) {
        Err(_) => Ok(None),
        Ok(source) => crate::integration_tests::runner_config::with_program(
            &path,
            &source,
            |program, source| {
                let bindings = shared::top_level_object_bindings(program);
                let mut local_seen = BTreeSet::new();
                let mut object_seen = BTreeSet::new();
                let mut inherited_ctx = Ctx {
                    project_base: None,
                    test_scope: ctx.test_scope,
                    source,
                    bindings,
                    module: None,
                    functions: super::super::top_level_function_bodies(program),
                    imports: super::super::import_bindings(program),
                    resolver: ctx.resolver,
                    path: &path,
                    seen: ctx.seen,
                    local_seen: &mut local_seen,
                    object_seen: &mut object_seen,
                    reassigned: super::super::shared::reassigned_program_names(program),
                };
                config_module::exported_config(program, &mut inherited_ctx)
            },
        )
        .and_then(|options| options),
    };
    ctx.seen.remove(&path);
    let inherited = inherited?;
    add_config_extends_provenance(options, &path, candidates.clone(), ctx);
    // The unread part of a base can have setup files, so it keeps the setup fallback.
    if inherited.as_ref().is_none_or(|config| config.partial) {
        add_unresolved_config_extends(options, specifier, candidates, ctx);
    }
    if let Some(inherited) = inherited {
        merge_inherited_options(options, inherited.options, &path);
    }
    Ok(())
}

fn merge_inherited_options(options: &mut Options, mut inherited: Options, path: &Path) {
    helpers::merge_inherited_workers(options, &mut inherited);
    deadline_inheritance::inherit_named_deadlines(options, &mut inherited, path);
    options.incomplete_projects |= inherited.incomplete_projects;
    options.hidden_fields |= inherited.hidden_fields;
    options.hidden_root |= inherited.hidden_root;
    options.replaced_fields |= inherited.replaced_fields;
    options.concurrent = options.concurrent.or(inherited.concurrent);
    normalize_inherited_root(&mut inherited, path);
    options.suites = inherited.suites.merged(std::mem::take(&mut options.suites));
    options.name = options.name.take().or(inherited.name);
    options.test_aliases = combined_aliases(
        std::mem::take(&mut options.test_aliases),
        inherited.test_aliases,
    );
    options.conditions = inherited
        .conditions
        .merged(std::mem::take(&mut options.conditions));
    options.aliases = combined_aliases(std::mem::take(&mut options.aliases), inherited.aliases);
    if options.root.is_none() && !options.unread_root {
        options.root = inherited.root;
        options.unread_root = inherited.unread_root;
        options.proven_only |= inherited.proven_only;
    }
    options.discovery_dir = options.discovery_dir.take().or(inherited.discovery_dir);
    if options.include.is_none() {
        options.include = inherited.include;
        options.proven_only |= inherited.proven_only;
    }
    // Vite joins the lists, so the project's own `include` does not settle it.
    options.include_gap.merge(inherited.include_gap);
    options.unread_exclude |= inherited.unread_exclude;
    options.exclude = combine_excludes(inherited.exclude, options.exclude.take());
    inherited
        .modules
        .extend(std::mem::take(&mut options.modules));
    options.modules = inherited.modules;
    if !options.setup_files_cleared {
        options.setup_files =
            crate::integration_tests::test_config::vitest::merge_setups::inherit_setup_files(
                inherited.setup_files,
                options.setup_files.take(),
            );
    }
    if !options.global_setup_cleared {
        options.global_setup =
            crate::integration_tests::test_config::vitest::merge_setups::inherit_setup_files(
                inherited.global_setup,
                options.global_setup.take(),
            );
    }
}

fn add_unresolved_config_extends(
    options: &mut Options,
    specifier: String,
    mut candidates: BTreeSet<PathBuf>,
    ctx: &Ctx<'_, '_>,
) {
    inherit_unresolved_deadlines(options, ctx);
    options.conditions.unknown = true;
    options.aliases = RuntimeAliases::Unknown;
    candidates.insert(ctx.path.to_path_buf());
    let extends_path = Path::new(&specifier);
    if extends_path.is_absolute() || specifier.starts_with('.') {
        let candidate = if extends_path.is_absolute() {
            extends_path.to_path_buf()
        } else {
            ctx.path
                .parent()
                .unwrap_or(Path::new("."))
                .join(extends_path)
        };
        candidates.insert(crate::codebase::ts_resolver::normalize_path(&candidate));
    }
    let declaration_line = ctx
        .source
        .find(&specifier)
        .map(|offset| crate::codebase::ts_source::line_number(ctx.source, offset as u32) as u32)
        .unwrap_or(1);
    let fallback = VitestSetupDependency {
        field: VitestSetupField::SetupFiles,
        specifier: None,
        dynamic_expression: None,
        needs_final_catalog_reparse: false,
        unresolved_config_extends: Some(specifier),
        config_extends_provenance: false,
        resolved_path: None,
        resolution_base: ctx.path.parent().unwrap_or(Path::new(".")).to_path_buf(),
        declaration_path: ctx.path.to_path_buf(),
        declaration_line,
        trigger_paths: candidates,
        resolver_candidate_paths: BTreeSet::new(),
        conservative_specifiers: BTreeSet::new(),
        transitive_trigger_paths: BTreeSet::new(),
    };
    append_setup_dependency(options, fallback);
}

fn add_config_extends_provenance(
    options: &mut Options,
    path: &Path,
    mut candidates: BTreeSet<PathBuf>,
    ctx: &Ctx<'_, '_>,
) {
    candidates.insert(path.to_path_buf());
    let provenance = VitestSetupDependency {
        field: VitestSetupField::SetupFiles,
        specifier: None,
        dynamic_expression: None,
        needs_final_catalog_reparse: false,
        unresolved_config_extends: None,
        config_extends_provenance: true,
        resolved_path: None,
        resolution_base: ctx.path.parent().unwrap_or(Path::new(".")).to_path_buf(),
        declaration_path: ctx.path.to_path_buf(),
        declaration_line: 1,
        trigger_paths: candidates,
        resolver_candidate_paths: BTreeSet::new(),
        conservative_specifiers: BTreeSet::new(),
        transitive_trigger_paths: BTreeSet::new(),
    };
    append_setup_dependency(options, provenance);
}
