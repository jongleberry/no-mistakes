use std::path::{Path, PathBuf};

pub fn global_config_trigger(
    root: &Path,
    changed_files: &[PathBuf],
    framework: Option<no_mistakes_core::tests::TestFramework>,
    prepared: &no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest,
) -> Option<(String, PathBuf)> {
    changed_files.iter().find_map(|file| {
        if prepared.is_dependency_only_manifest(file, framework) {
            return None;
        }
        global_input(root, file, prepared)
    })
}

/// Framework plans compare `.no-mistakes.yml`/`.yaml` at both endpoints, so
/// an unrelated framework's formatting-only edit does not invalidate them.
/// All other historical global configuration triggers retain their existing
/// unconditional behavior.
pub fn excluding_v2_config(
    root: &Path,
    changed_files: &[PathBuf],
    framework: Option<no_mistakes_core::tests::TestFramework>,
    prepared: &no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest,
) -> Option<(String, PathBuf)> {
    changed_files.iter().find_map(|file| {
        if prepared.is_dependency_only_manifest(file, framework) {
            return None;
        }
        if no_mistakes_core::tests::config_invalidation::automatic_input(root, file) {
            return None;
        }
        global_input(root, file, prepared)
    })
}

fn global_input(
    root: &Path,
    file: &Path,
    prepared: &no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest,
) -> Option<(String, PathBuf)> {
    if let Some(hit) = global_input_at(root, file, file, prepared) {
        return Some(hit);
    }
    let links = prepared.source_store().plan_links.get()?;
    links
        .directory_aliases(file)
        .into_iter()
        .find_map(|alias| global_input_at(root, &alias, file, prepared))
}

fn global_input_at(
    root: &Path,
    candidate: &Path,
    real_file: &Path,
    prepared: &no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest,
) -> Option<(String, PathBuf)> {
    let real_relative = super::relative_path(root, real_file);
    let candidate_relative = super::relative_path(root, candidate);
    let trigger = || {
        (
            format!("Global configuration file changed: {real_relative}"),
            real_file.to_owned(),
        )
    };
    if is_global_config_path(root, candidate, &candidate_relative) {
        return Some(trigger());
    }
    let extension = candidate.file_name()?.to_str()?.strip_prefix("proxy.")?;
    let dir = candidate.parent()?;
    let project = if dir.file_name().is_some_and(|name| name == "src") && dir != root {
        dir.parent().unwrap_or(dir)
    } else {
        dir
    };
    if project != root && !super::deleted_trace::next_project_root(project) {
        return None;
    }
    let sources = prepared.source_store();
    let path = no_mistakes_rule_kernel::config::frontend::NEXT_CONFIG_NAMES
        .iter()
        .find_map(|name| sources.validated_regular_path(project, &project.join(name)))?;
    let result = sources
        .read_source_path(&path)
        .map_err(|error| anyhow::anyhow!("{error}"))
        .and_then(|source| {
            no_mistakes_core::ast::with_program(&path, &source, |program, _| {
                no_mistakes_playwright::nextjs_redirect_destinations::mappings::accepts_page_extension(
                    program, extension,
                )
            })
        })
        .and_then(|matched| matched.ok_or_else(|| anyhow::anyhow!("cannot statically determine pageExtensions")));
    match result {
        Ok(matches) => matches.then(trigger),
        Err(error) => {
            let config = super::relative_path(root, &path);
            Some((
                format!(
                    "Cannot verify whether {real_relative} is a proxy. Check {config}: {error}"
                ),
                real_file.to_owned(),
            ))
        }
    }
}

fn is_global_config_path(root: &Path, absolute: &Path, relative: &str) -> bool {
    if no_mistakes_core::tests::config_invalidation::automatic_input(root, absolute) {
        return true;
    }
    if matches!(
        relative,
        "package.json"
            | "pnpm-workspace.yaml"
            | "tsconfig.json"
            | ".no-mistakes.yml"
            | ".no-mistakes.yaml"
    ) {
        return true;
    }

    let Some(name) = absolute.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    if !matches!(
        name,
        "next.config.js"
            | "next.config.mjs"
            | "next.config.ts"
            | "next.config.mts"
            | "proxy.js"
            | "proxy.mjs"
            | "proxy.ts"
            | "proxy.mts"
            | "middleware.js"
            | "middleware.mjs"
            | "middleware.ts"
            | "middleware.mts"
    ) {
        return false;
    }

    absolute
        .parent()
        .is_some_and(|parent| parent == root || super::deleted_trace::next_project_root(parent))
}

pub fn discover_all_tests_from_prepared(
    prepared: &no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest,
) -> Vec<PathBuf> {
    no_mistakes_core::codebase::ts_source::discover_files_from_visible(
        &prepared.root,
        &prepared.config.filesystem.skip_directories,
        prepared.root_visible_paths(),
    )
    .into_iter()
    .filter(|file| {
        prepared
            .visible_paths
            .classification_for(&prepared.root, file)
            .is_some_and(|classification| classification.target_is_file())
    })
    .filter(|file| prepared.test_filter().is_match(&prepared.root, file))
    .collect()
}

#[cfg(test)]
#[path = "global_config_tests.rs"]
mod tests;
