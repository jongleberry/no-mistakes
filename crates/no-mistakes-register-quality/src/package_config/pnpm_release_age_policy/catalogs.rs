//! What a `catalog:` or `catalog:<name>` spec stands for. A catalog entry can
//! be a `workspace:` or `link:` source, which nothing downloads.

use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::codebase::workspaces;
use serde_json::Value as Json;
use std::path::Path;

/// `(manifest, package, catalog)` to the spec the catalog holds.
pub(super) type Catalogs = Box<dyn Fn(&Path, &str, &str) -> Option<String>>;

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
    Box::new(move |_, name, catalog| catalogs.get(catalog, name).map(|hit| hit.specifier.clone()))
}

/// Bun's catalogs. A manifest at or below `lockfile`'s directory checks the
/// `package.json` beside `lockfile` first, then falls back to the analysis
/// root's `package.json`; every other manifest checks only the analysis root's.
pub(super) fn bun(root: &Path, lockfile: &Path, sources: &SourceStore) -> Catalogs {
    let lockfile_dir = no_mistakes_core::codebase::ts_resolver::normalize_path(
        lockfile.parent().unwrap_or(lockfile),
    );
    let root_dir = no_mistakes_core::codebase::ts_resolver::normalize_path(root);
    let nested_manifest =
        no_mistakes_invocation::RepoPath::resolve_os_path(&lockfile_dir, "package.json");
    let root_manifest =
        no_mistakes_invocation::RepoPath::resolve_os_path(&root_dir, "package.json");
    let nested = (nested_manifest != root_manifest)
        .then(|| sources.parse_json_path(&nested_manifest).ok())
        .flatten();
    let root_doc = sources.parse_json_path(&root_manifest).ok();
    Box::new(move |manifest, name, catalog| {
        let in_lockfile_dir = no_mistakes_core::codebase::ts_resolver::normalize_path(manifest)
            .starts_with(&lockfile_dir);
        if in_lockfile_dir {
            nested
                .as_deref()
                .and_then(|doc| bun_catalog_entry(doc, name, catalog))
                .or_else(|| {
                    root_doc
                        .as_deref()
                        .and_then(|doc| bun_catalog_entry(doc, name, catalog))
                })
        } else {
            root_doc
                .as_deref()
                .and_then(|doc| bun_catalog_entry(doc, name, catalog))
        }
    })
}

fn bun_catalog_entry(manifest: &Json, name: &str, catalog: &str) -> Option<String> {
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
}
