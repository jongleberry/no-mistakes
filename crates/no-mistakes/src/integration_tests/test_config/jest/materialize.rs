use super::mapper::{expand_root_dir_in_value, ModuleNameMapperResolver};
use super::matchers::{build_exclude_globs, build_include_globs};
use super::JestRawOptions;
use crate::codebase::ts_resolver::{normalize_path, ImportResolution};
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::PathSet;
use crate::integration_tests::types::{
    ConfigProject, DeadlineInheritance, ModuleNameMapping, VitestSetupDependency,
};
use anyhow::Result;
use std::path::{Path, PathBuf};

const DEFAULT_IGNORE_PATTERNS: &[&str] = &["/node_modules/"];

pub(super) struct MaterializeContext<'a> {
    pub(super) root: &'a Path,
    pub(super) raw_config: &'a str,
    pub(super) config_dir: &'a Path,
    pub(super) visible_files: Option<&'a PathSet>,
    pub(super) resolver: &'a dyn ImportResolution,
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
    options: JestRawOptions,
) -> Result<ConfigProject> {
    let effective_root_dir =
        resolve_effective_root_dir(ctx.config_dir, options.root_dir.as_deref());
    let effective_roots = resolve_roots(&effective_root_dir, options.roots.as_deref());
    let scope_dir = if effective_roots.len() == 1 {
        &effective_roots[0]
    } else {
        &effective_root_dir
    };
    let scope = relative_slash_path(ctx.root, scope_dir);
    let scope = if scope.is_empty() {
        ".".to_string()
    } else {
        scope
    };

    let mut compiler = super::matchers::JestPatterns {
        path: ctx.root.join(ctx.raw_config),
        warnings: Vec::new(),
    };
    let include = build_include_globs(
        ctx.root,
        &effective_root_dir,
        &effective_roots,
        options.test_match.as_deref(),
        options.test_regex.as_deref(),
        ctx.visible_files,
        &mut compiler,
    )?;
    let ignore_patterns = options.test_path_ignore_patterns.unwrap_or_else(|| {
        DEFAULT_IGNORE_PATTERNS
            .iter()
            .map(|s| (*s).to_string())
            .collect()
    });
    let exclude = build_exclude_globs(
        ctx.root,
        &effective_root_dir,
        &effective_roots,
        &include,
        &ignore_patterns,
        ctx.visible_files,
        &mut compiler,
    )?;

    let module_name_mapper = options
        .module_name_mapper
        .into_iter()
        .filter(|(pattern, _)| {
            compiler
                .compile("moduleNameMapper", pattern, pattern)
                .is_some()
        })
        .map(|(pattern, replacements)| ModuleNameMapping {
            pattern,
            replacements: replacements
                .into_iter()
                .map(|r| expand_root_dir_in_value(&r, &effective_root_dir))
                .collect(),
        })
        .collect::<Vec<_>>();
    let mapper_resolver = ModuleNameMapperResolver::new(ctx.resolver, &module_name_mapper)?;

    let mut setups = Vec::new();
    for mut setup in options.setup_files {
        normalize_and_resolve_setup(&mut setup, &effective_root_dir, ctx.root, &mapper_resolver);
        setups.push(setup);
    }
    for mut setup in options.global_setup {
        let base = if setup.resolution_base.as_os_str().is_empty() {
            effective_root_dir.clone()
        } else {
            setup.resolution_base.clone()
        };
        normalize_and_resolve_setup(&mut setup, &base, ctx.root, &mapper_resolver);
        setups.push(setup);
    }

    Ok(ConfigProject {
        config: Some(ctx.raw_config.to_string()),
        workspace: false,
        policy_name: options.display_name.clone(),
        runner_project_arg: options.display_name,
        scope: Some(scope),
        include,
        exclude,
        directory_fallback: None,
        declared_deadlines: options.deadlines,
        matcher_warnings: compiler.warnings,
        vitest_concurrent: false,
        vitest_setup: setups,
        module_name_mapper,
    })
}

fn normalize_and_resolve_setup(
    setup: &mut VitestSetupDependency,
    base: &Path,
    root: &Path,
    resolver: &dyn ImportResolution,
) {
    if let Some(specifier) = setup.specifier.as_mut() {
        *specifier = expand_setup_specifier(specifier, base);
    }
    crate::integration_tests::resolve_setup_dependencies(
        std::iter::once(setup),
        base,
        root,
        resolver,
    );
}

fn expand_setup_specifier(specifier: &str, root_dir: &Path) -> String {
    if let Some(rest) = specifier.strip_prefix("<rootDir>/") {
        if rest.starts_with("../") || rest.starts_with("./") {
            return rest.to_string();
        }
        return format!("./{rest}");
    }
    if specifier.contains("<rootDir>") {
        return expand_root_dir_in_value(specifier, root_dir);
    }
    specifier.to_string()
}

fn resolve_roots(effective_root_dir: &Path, roots: Option<&[String]>) -> Vec<PathBuf> {
    let Some(roots) = roots.filter(|roots| !roots.is_empty()) else {
        return vec![effective_root_dir.to_path_buf()];
    };
    roots
        .iter()
        .map(|entry| {
            let expanded = expand_root_dir_in_value(entry, effective_root_dir);
            let path = Path::new(&expanded);
            if path.is_absolute() {
                normalize_path(path)
            } else {
                normalize_path(&effective_root_dir.join(path))
            }
        })
        .collect()
}
