//! What a `catalog:` or `catalog:<name>` spec stands for. A catalog entry can
//! be a `workspace:` or `link:` source, which nothing downloads.

use crate::codebase::ts_source::SourceStore;
use crate::codebase::workspaces;
use serde_json::Value as Json;
use std::path::Path;

/// `(package, catalog)` to the spec the catalog holds.
pub(super) type Catalogs = Box<dyn Fn(&str, &str) -> Option<String>>;

/// The catalogs of `pnpm-workspace.yaml` and the files it includes.
pub(super) fn pnpm(workspace: &Path, yaml: &str, sources: &SourceStore) -> Catalogs {
    let dir = workspace.parent().unwrap_or(workspace);
    // An include that cannot be read holds no catalog, so its names still
    // count as registry packages and are reported.
    let catalogs = workspaces::resolve_pnpm_include(dir, yaml, |path| {
        no_mistakes_rule_kernel::source_access::reread_source(sources, path)
    })
    .map(|resolved| resolved.catalogs)
    .unwrap_or_default();
    Box::new(move |name, catalog| {
        catalogs
            .get(catalog, name)
            .map(|hit| hit.specifier.clone())
    })
}

/// Bun's catalogs, in the `package.json` beside the lockfile or its `workspaces` table.
pub(super) fn bun(lockfile: &Path, sources: &SourceStore) -> Catalogs {
    let dir = lockfile.parent().unwrap_or(lockfile);
    let path = no_mistakes_invocation::RepoPath::resolve_os_path(dir, "package.json");
    let manifest = sources.parse_json_path(&path).ok();
    Box::new(move |name, catalog| {
        let manifest = manifest.as_deref()?;
        [manifest.get("workspaces"), Some(manifest)]
            .into_iter()
            .flatten()
            .find_map(|table| {
                let entries = match catalog {
                    "" | "default" => table.get("catalog"),
                    named => table.get("catalogs").and_then(|all| all.get(named)),
                };
                entries?.get(name).and_then(Json::as_str).map(String::from)
            })
    })
}
