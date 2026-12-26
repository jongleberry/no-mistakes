use super::model::{FileFacts, RouteSite};
use super::normalize::join_paths_for_matching;
use super::types::{Diagnostic, Severity};
use crate::codebase::ts_resolver::ImportResolution;
use no_mistakes_ts_analysis::server_routes_extract::model::HonoExport;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

// Hono overloads the first argument. Decide which calls selected a string
// only after the shared resolver can see the exporting module's facts.
pub(super) fn imported_routes(
    root: &Path,
    path: &Path,
    file: &FileFacts,
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &dyn ImportResolution,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<RouteSite> {
    let mut routes = Vec::new();
    let mut paths: Vec<Option<&str>> = Vec::new();
    for group in &file.hono_imports {
        let value = file
            .imports
            .iter()
            .find(|import| import.local == group.local)
            .and_then(|import| {
                let target = resolver.resolve(&import.source, path)?;
                facts.get(&target)?.hono_exports.get(&import.imported)
            });
        let (current, skip_selector) = match value {
            Some(HonoExport::Path(value)) => (Some(value.as_str()), group.select_only),
            Some(HonoExport::Handler) => {
                let current = group
                    .previous
                    .map_or(group.fallback.as_deref(), |i| paths[i]);
                (current, false)
            }
            None => {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    file: super::source::relative_string(root, path),
                    line: group.sites[0].line,
                    message: "Cannot resolve Hono route path".into(),
                });
                (None, false)
            }
        };
        paths.push(current);
        if let Some(current) = current {
            let full = join_paths_for_matching(&group.prefix, current);
            for mut site in group.sites.iter().skip(usize::from(skip_selector)).cloned() {
                site.raw_path.clone_from(&full);
                site.path.clone_from(&full);
                routes.push(site);
            }
        }
    }
    routes
}
