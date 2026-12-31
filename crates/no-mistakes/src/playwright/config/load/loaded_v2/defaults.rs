use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

/// Legacy zero-signal fallback: no `type: nextjs` project is configured and
/// none could be inferred at all, so there is no [`FrontendApp`] to derive a
/// route root from. Retained unchanged (still only probes `<nextjs_root>/app`,
/// not `<nextjs_root>/src/app`) because this deepest fallback tier is not the
/// path #625 reported — that case always has a resolvable [`FrontendApp`],
/// which already applies the `src/app`-preferred probe.
pub(super) fn default_frontend_root(
    root: &Path,
    nextjs_root: &str,
    visible_paths: &[PathBuf],
    snapshot: &crate::playwright::fsutil::VisiblePathSnapshot,
) -> String {
    let app_root = RepoPath::parse(nextjs_root)
        .and_then(|base| base.join("app"))
        .map_or_else(
            |_| format!("{}/app", nextjs_root.trim_end_matches(['/', '\\'])),
            RepoPath::into_string,
        );
    let absolute_app_root =
        crate::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(root, &app_root));
    if visible_paths.iter().any(|path| {
        crate::codebase::ts_resolver::normalize_path(path).starts_with(&absolute_app_root)
    }) {
        return app_root;
    }
    if let [kit] = crate::playwright::sveltekit::detect_sveltekit_workspace(root, snapshot, None)
        .apps
        .as_slice()
    {
        let target = if kit.routes_unreadable {
            &kit.package_root
        } else {
            &kit.routes_dir
        };
        let rel = crate::codebase::ts_source::relative_slash_path(root, target);
        return if rel.is_empty() { ".".to_string() } else { rel };
    }
    nextjs_root.to_string()
}
