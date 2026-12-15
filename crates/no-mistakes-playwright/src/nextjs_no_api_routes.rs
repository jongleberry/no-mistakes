use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::disable_comments::{
    has_disable_file_comment, has_disable_line_comment,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_ts_facts::extract::is_indexable;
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
