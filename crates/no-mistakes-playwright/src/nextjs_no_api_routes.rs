use anyhow::{Context, Result};
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::disable_comments::{
    has_disable_file_comment, has_disable_line_comment,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_ts_facts::extract::is_indexable;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "nextjs-no-api-routes";

pub fn finding_for_file(
    root: &Path,
    target_roots: &[PathBuf],
    path: &Path,
    source: &str,
    defer_suppression: bool,
) -> Option<RuleFinding> {
    if !defer_suppression
        && (has_disable_file_comment(source, RULE_ID)
            || has_disable_line_comment(source, 1, RULE_ID))
    {
        return None;
    }
    if !target_roots
        .iter()
        .any(|target_root| path.starts_with(target_root))
    {
        return None;
    }
    if !is_nextjs_api_route(path, target_roots) {
        return None;
    }
    Some(RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: relative_slash_path(root, path),
        line: 1,
        message:
            "Next.js API/server routes are disabled; move server endpoints out of the Next.js app"
                .to_string(),
        import: None,
        target: None,
    })
}

pub fn is_nextjs_api_route(path: &Path, target_roots: &[PathBuf]) -> bool {
    if !is_indexable(path) {
        return false;
    }
    target_roots.iter().any(|target_root| {
        let Ok(rel) = RepoPath::from_os_path(target_root, path) else {
            return false;
        };
        is_app_route_handler(&rel) || is_pages_api_route(&rel)
    })
}

fn is_app_route_handler(rel: &RepoPath) -> bool {
    (rel.starts_with_dir("app") || rel.starts_with_dir("src/app"))
        && rel.file_name().is_some_and(route_handler_filename)
        && !crate::routes::private_app_folder(Path::new(rel.as_str()))
}

fn route_handler_filename(name: &str) -> bool {
    matches!(
        name,
        "route.js"
            | "route.jsx"
            | "route.ts"
            | "route.tsx"
            | "route.mjs"
            | "route.mts"
            | "route.cjs"
            | "route.cts"
    )
}

fn is_pages_api_route(rel: &RepoPath) -> bool {
    rel.starts_with_dir("pages/api") || rel.starts_with_dir("src/pages/api")
}

pub struct LoadedSourceItem {
    pub path: PathBuf,
    pub source: String,
}

pub fn load_routes(files: &[PathBuf], target_roots: &[PathBuf]) -> Result<Vec<LoadedSourceItem>> {
    files
        .par_iter()
        .filter(|path| {
            target_roots
                .iter()
                .any(|target_root| path.starts_with(target_root))
                && is_nextjs_api_route(path, target_roots)
        })
        .map(|path| -> Result<LoadedSourceItem> {
            let source = std::fs::read_to_string(path)
                .with_context(|| format!("failed to read {}", path.display()))?;
            Ok(LoadedSourceItem {
                path: path.clone(),
                source,
            })
        })
        .collect::<Result<Vec<_>>>()
}
pub fn evaluate_routes<T: Sync>(
    root: &Path,
    target_roots: &[PathBuf],
    items: &[T],
    path_for: &(impl Fn(&T) -> &Path + Sync),
    source_for: &(impl Fn(&T) -> &str + Sync),
    matches: impl Fn(&Path) -> bool + Sync,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    items
        .par_iter()
        .filter_map(|item| {
            let path = path_for(item);
            let source = source_for(item);
            matches(path)
                .then(|| finding_for_file(root, target_roots, path, source, defer_suppression))
                .flatten()
        })
        .collect::<Vec<_>>()
}

pub mod prepared;

#[cfg(test)]
mod evaluation_tests;
