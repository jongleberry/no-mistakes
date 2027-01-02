use super::mapper::{expand_root_dir_in_value, ModuleNameMapperResolver};
use super::matchers::build_match_globs;
use super::project_paths::resolve_roots;
use super::JestRawOptions;
use crate::codebase::ts_resolver::{normalize_path, ImportResolution};
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::PathSet;
use crate::integration_tests::types::{
    ConfigProject, DeadlineInheritance, ModuleNameMapping, VitestSetupDependency,
};
use anyhow::Result;
use no_mistakes_testing_engine::vitest_project_merge::{
    ModuleExtensions, RunConfig, RuntimeAliases,
};
use std::path::{Path, PathBuf};
pub(super) struct MaterializeContext<'a> {
    pub(super) root: &'a Path,
    pub(super) raw_config: &'a str,
    pub(super) config_dir: &'a Path,
    pub(super) visible_files: Option<&'a PathSet>,
    pub(super) resolver: &'a dyn ImportResolution,
    pub(super) with_matchers: bool,
}

pub(super) fn resolve_effective_root_dir(config_dir: &Path, root_dir: Option<&str>) -> PathBuf {
    match root_dir {
        Some(raw) => normalize_path(&config_dir.join(raw)),
        None => normalize_path(config_dir),
    }
}

pub(super) fn inherit_root_options(
    child: &mut JestRawOptions,
    parent: &JestRawOptions,
    parent_path: &Path,
    parent_root_dir: &Path,
) {
    if matches!(child.module_extensions, ModuleExtensions::Inherit) {
        child.module_extensions = parent.module_extensions.clone();
    }
    child
        .imported_configs
        .extend(parent.imported_configs.iter().cloned());
    for setup in &parent.global_setup {
        let mut inherited = setup.clone();
        inherited.resolution_base = parent_root_dir.to_path_buf();
        if let Some(specifier) = inherited.specifier.as_mut() {
            *specifier = expand_setup_specifier(specifier, parent_root_dir);
        }
        child.global_setup.push(inherited);
    }
    if child.deadlines.case.is_none() {
        if let Some(mut case) = parent.deadlines.case.clone() {
            case.inherited_through.push(DeadlineInheritance {
                path: parent_path.to_path_buf(),
                project: parent.display_name.clone(),
            });
            child.deadlines.case = Some(case);
        }
    }
}

pub(super) fn materialize_project(
    ctx: MaterializeContext<'_>,
    mut options: JestRawOptions,
) -> Result<ConfigProject> {
    let written = options.written.take();
    if let Some(patterns) = &mut options.test_match {
        for pattern in patterns {
            *pattern = super::test_match::normalize_pattern(pattern);
        }
    }
    let effective_root_dir =
        resolve_effective_root_dir(ctx.config_dir, options.root_dir.as_deref());
    let effective_roots = resolve_roots(ctx.root, &effective_root_dir, options.roots.as_deref());
    let linked = crate::integration_tests::runner_config::linked_visible_files(
        "jest",
        ctx.raw_config,
        options.display_name.as_deref(),
        &effective_roots,
        ctx.visible_files,
    );
    let scope_dir = match effective_roots.as_slice() {
        [only] => only,
        _ => &effective_root_dir,
    };
    let scope = relative_slash_path(ctx.root, scope_dir);
    let scope = if scope.is_empty() { ".".into() } else { scope };

    let mut compiler = super::matchers::JestPatterns {
        path: ctx.root.join(ctx.raw_config),
        warnings: Vec::new(),
    };
    let (include, exclude) = build_match_globs(
        ctx.root,
        &effective_root_dir,
        &effective_roots,
        &options,
        linked.as_ref().or(ctx.visible_files),
        &mut compiler,
    )?;
    let unproven_include = if options.widen_for_plan {
        super::test_match::widen_roots_globs(ctx.root, &effective_roots)
    } else {
        Vec::new()
    };

    let for_rules = written.map_or_else(|| options.clone(), |written| *written);

    let mapper_count = options.module_name_mapper.len();
    let module_name_mapper = std::mem::take(&mut options.module_name_mapper)
        .into_iter()
        .filter(|(pattern, _)| {
            compiler
                .compile("moduleNameMapper", pattern, pattern)
                .is_some()
        })
        .map(|(pattern, replacements)| {
            let require_from = options.require_resolve_mappers.remove(&pattern);
            ModuleNameMapping {
                pattern,
                replacements: replacements
                    .into_iter()
                    .map(|r| expand_root_dir_in_value(&r, &effective_root_dir))
                    .collect(),
                require_from,
                alias: None,
            }
        })
        .collect::<Vec<_>>();
    let mapper_resolver = ModuleNameMapperResolver::new(ctx.resolver, &module_name_mapper)?;
    let mut jest = ctx
        .with_matchers
        .then(|| super::judged::judged(&ctx, for_rules, &mapper_resolver))
        .transpose()?
        .map(Box::new);

    options.write_module_settings(&mut jest);
    let imported = options
        .imported_configs
        .iter()
        .map(|p| relative_slash_path(ctx.root, p))
        .collect();
    let mut setups = Vec::new();
    for mut setup in options.setup_files.into_iter().chain(options.global_setup) {
        let base = if setup.resolution_base.as_os_str().is_empty() {
            effective_root_dir.clone()
        } else {
            setup.resolution_base.clone()
        };
        normalize_and_resolve_setup(&mut setup, &base, ctx.root, &mapper_resolver);
        setups.push(setup);
    }

    let mut project = ConfigProject {
        config: Some(ctx.raw_config.to_string()),
        run_config: RunConfig::with_imported(None, imported),
        workspace: false,
        policy_name: options.display_name.clone(),
        runner_project_arg: options.display_name,
        scope: Some(scope),
        include,
        exclude,
        jest,
        directory_fallback: None,
        declared_deadlines: options.deadlines,
        unproven_include,
        any_folder: Default::default(),
        matcher_warnings: compiler.warnings,
        vitest_conditions: Default::default(),
        runtime_aliases: if options.mapper_unread || mapper_count != module_name_mapper.len() {
            RuntimeAliases::Unknown
        } else {
            Default::default()
        },
        unread_vitest_aliases: Vec::new(),
        additional_suites: Vec::new(),
        vitest_concurrent: false,
        playwright_storage_state: None,
        playwright_patterns: None,
        playwright_dependencies: Vec::new(),
        playwright_name_unresolved: false,
        vitest_setup: setups,
        module_name_mapper,
    };
    super::babel::record(
        &MaterializeContext {
            visible_files: linked.as_ref().or(ctx.visible_files),
            ..ctx
        },
        &effective_root_dir,
        &effective_roots,
        options.transforms,
        &mut project,
    );
    Ok(project)
}

mod setup;
use setup::expand_setup_specifier;
pub(super) use setup::normalize_and_resolve_setup;
