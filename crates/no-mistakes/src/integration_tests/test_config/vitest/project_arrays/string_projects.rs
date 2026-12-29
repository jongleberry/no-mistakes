use super::function_returns::{line_for_offset, unresolved_entry};
use super::{config_module, import_bindings, shared, top_level_function_bodies, Ctx, Options};
use anyhow::Result;
use globset::GlobBuilder;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod config_paths;
mod folder_configs;
mod nested;
mod roots;
use config_paths::is_runtime_project_source;
pub(super) use config_paths::is_vitest_project_config;
use folder_configs::folder_config_paths;
pub(super) use roots::string_project_roots;
pub(in crate::integration_tests::test_config::vitest) use roots::string_project_roots_with_resolver;

/// Parse static project config files through the same object/config extractor
/// as inline projects; never execute the config.
pub(super) fn string_project_options_for_paths(
    paths: impl IntoIterator<Item = PathBuf>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Vec<Options>> {
    let modern =
        super::super::defaults::modern_projects(ctx.path.parent().unwrap_or(Path::new(".")));
    paths
        .into_iter()
        .map(|path| parse_projects(&path, ctx.resolver, ctx.seen, modern))
        .collect::<Result<Vec<_>>>()
        .map(|options| options.into_iter().flatten().collect())
}

pub(super) fn string_project_paths(specifier: &str, ctx: &Ctx<'_, '_>) -> Vec<PathBuf> {
    string_project_paths_with_resolver(specifier, ctx.path, project_base(ctx), ctx.resolver)
}

fn project_base<'a>(ctx: &'a Ctx<'_, '_>) -> &'a Path {
    ctx.project_base
        .as_deref()
        .unwrap_or_else(|| ctx.path.parent().unwrap_or(Path::new(".")))
}

pub(in crate::integration_tests::test_config::vitest) fn string_project_paths_with_resolver(
    specifier: &str,
    declaration_path: &Path,
    base: &Path,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
) -> Vec<PathBuf> {
    let mut paths = BTreeSet::new();
    let Some(visible) = resolver.visible_files() else {
        if is_file_like_project_specifier(specifier) {
            let importer = base.join(declaration_path.file_name().unwrap_or_default());
            if let Some(path) = resolver.resolve(specifier, &importer) {
                if is_runtime_project_source(&path) {
                    paths.insert(path);
                }
            }
        }
        return paths.into_iter().collect();
    };
    let pattern = project_pattern(base, specifier);
    let has_glob = specifier.contains(['*', '?', '[', '{']);
    let direct_glob = has_glob.then(|| {
        GlobBuilder::new(&slash_path(&pattern))
            .literal_separator(true)
            .build()
            .map(|glob| glob.compile_matcher())
    });
    let visible_paths = visible.visible_cache_key();
    for path in &visible_paths {
        let direct_match = match &direct_glob {
            Some(Ok(glob)) => glob.is_match(slash_path(path)),
            Some(Err(_)) => false,
            None => path == &pattern,
        };
        if direct_match {
            paths.insert(path.clone());
        }
    }
    paths.extend(folder_config_paths(specifier, base, &visible_paths));
    paths.into_iter().collect()
}

// Only the project specifier is a glob. Escape the literal directory before
// joining so that parent components still remove the right directory.
fn project_pattern(base: &Path, specifier: &str) -> PathBuf {
    let escaped;
    let base = if specifier.contains(['*', '?', '[', '{']) {
        escaped = globset::escape(&slash_path(base));
        Path::new(&escaped)
    } else {
        base
    };
    crate::codebase::ts_resolver::normalize_path(&base.join(specifier.trim_start_matches("./")))
}

fn is_file_like_project_specifier(specifier: &str) -> bool {
    let path = Path::new(specifier);
    is_runtime_project_source(path) || crate::integration_tests::is_vitest_project_array_path(path)
}

fn slash_path(path: &Path) -> String {
    no_mistakes_invocation::RepoPath::slash_portable_display(path)
}

pub(in crate::integration_tests::test_config::vitest) fn parse_string_project_with_resolver(
    path: &Path,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
    seen: &mut BTreeSet<PathBuf>,
) -> Result<Option<Options>> {
    Ok(parse_projects(path, resolver, seen, false)?.pop())
}

fn parse_projects(
    path: &Path,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
    seen: &mut BTreeSet<PathBuf>,
    modern: bool,
) -> Result<Vec<Options>> {
    if !seen.insert(path.to_path_buf()) {
        return Ok(Vec::new());
    }
    let result = match crate::integration_tests::runner_config::read_request_source(path) {
        Err(_) => Ok(Vec::new()),
        Ok(source) if is_runtime_project_source(path) => {
            crate::integration_tests::runner_config::with_program(
                path,
                &source,
                |program, source| {
                    parse_string_project_program(program, source, path, resolver, seen, modern)
                },
            )
            .and_then(|options| options)
        }
        Ok(source) => crate::ast::with_recovered_typescript_program_observed(
            path,
            source,
            || {},
            |program, source, diagnostic| {
                diagnostic.map_or_else(
                    || parse_string_project_program(program, source, path, resolver, seen, modern),
                    |diagnostic| Err(anyhow::anyhow!(diagnostic)),
                )
            },
        )
        .and_then(|options| options),
    };
    seen.remove(path);
    result
}

fn parse_string_project_program(
    program: &oxc_ast::ast::Program<'_>,
    source: &str,
    path: &Path,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
    seen: &mut BTreeSet<PathBuf>,
    modern: bool,
) -> Result<Vec<Options>> {
    let mut local_seen = BTreeSet::new();
    let mut object_seen = BTreeSet::new();
    let mut project_ctx = Ctx {
        project_base: None,
        test_scope: Default::default(),
        source,
        bindings: shared::top_level_object_bindings(program),
        module: None,
        functions: top_level_function_bodies(program),
        imports: import_bindings(program),
        resolver,
        path,
        seen,
        local_seen: &mut local_seen,
        object_seen: &mut object_seen,
        reassigned: crate::integration_tests::test_config::shared::reassigned_program_names(
            program,
        ),
    };
    let Some(config) = config_module::exported_config(program, &mut project_ctx)? else {
        return Ok(Vec::new());
    };
    if let Some(offset) = config.gap {
        let line = line_for_offset(source, offset);
        crate::integration_tests::runner_config::record_unresolved_vitest_projects(path, line);
    }
    if modern && config.read && !config.projects.options.is_empty() {
        return Ok(nested::expand(
            path,
            config.options,
            config.projects.options,
        ));
    }
    let mut options = if config.read {
        config.options
    } else {
        unresolved_entry()
    };
    options.standalone_config = true;
    options.config_base = path.parent().map(Path::to_path_buf);
    options.standalone_config_path = Some(path.to_path_buf());
    Ok(vec![options])
}

#[cfg(test)]
mod tests;
