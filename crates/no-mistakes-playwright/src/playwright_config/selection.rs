use super::load::{resolved_config_path, select_loaded};
use super::{parse, GraphProjectResolver, PlaywrightConfig, UnresolvedProjects};
use crate::schema::UnresolvedProjects as UnresolvedSiteSet;
use anyhow::Result;
use no_mistakes_ts_analysis::source_access::{read_prepared_or_open, SourceAccess};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub fn load_with_resolver(
    root: &Path,
    paths: &[PathBuf],
    selected: Option<&str>,
    sources: Option<&dyn SourceAccess>,
    graph: Option<&dyn GraphProjectResolver>,
    unresolved_sites: Option<&UnresolvedSiteSet>,
) -> Result<PlaywrightConfig> {
    let read = |path: &PathBuf| -> Result<_> {
        let path = resolved_config_path(root, path);
        let source = read_prepared_or_open(sources, &path).map_err(|error| {
            anyhow::anyhow!("Cannot read Playwright config {}: {error}", path.display())
        })?;
        let (config, failures) = parse::parse_selection(
            &source,
            &path,
            path.parent().unwrap_or(root),
            sources,
            graph.map(|g| (g, selected)),
            selected.is_none() && paths.len() == 1,
        )?;
        Ok(((path, config), failures))
    };
    let parsed: Vec<_> = if crate::ast::request_parse_cache_active() {
        paths.iter().map(read).collect::<Result<_>>()?
    } else {
        paths.par_iter().map(read).collect::<Result<_>>()?
    };
    let mut loaded = Vec::with_capacity(parsed.len());
    for (entry, failures) in parsed {
        for (_, error) in failures {
            let Some(unresolved) = error.downcast_ref::<UnresolvedProjects>() else {
                return Err(error);
            };
            if selected
                .zip(entry.1.name.as_deref())
                .is_some_and(|(want, name)| want != name)
            {
                continue;
            }
            if let Some(issues) = unresolved_sites {
                issues
                    .lock()
                    .unwrap()
                    .insert(crate::schema::UnresolvedPlaywrightProject {
                        path: entry.0.clone(),
                        line: unresolved.1,
                        cause: unresolved.2,
                    });
                continue;
            }
            return Err(error);
        }
        loaded.push(entry);
    }
    select_loaded(root, paths, selected, &loaded)
}
