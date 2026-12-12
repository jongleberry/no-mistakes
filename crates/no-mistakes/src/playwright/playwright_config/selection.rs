use super::load::{resolved_config_path, select_loaded};
use super::{parse, PlaywrightConfig, UnresolvedProjects};
use crate::codebase::ts_source::SourceStore;
use anyhow::Result;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(crate) fn load(
    root: &Path,
    paths: &[PathBuf],
    selected: Option<&str>,
    sources: Option<&SourceStore>,
    mut graph_warnings: Option<&mut Vec<String>>,
) -> Result<PlaywrightConfig> {
    let read = |path: &PathBuf| -> Result<_> {
        let path = resolved_config_path(root, path);
        let source = SourceStore::read_prepared_or_open(sources, &path).map_err(|error| {
            anyhow::anyhow!("Cannot read Playwright config {}: {error}", path.display())
        })?;
        let (config, failures) =
            parse::parse_partial(&source, &path, path.parent().unwrap_or(root))?;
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
            if !error.is::<UnresolvedProjects>() {
                return Err(error);
            }
            if selected
                .zip(entry.1.name.as_deref())
                .is_some_and(|(want, name)| want != name)
            {
                continue;
            }
            if let Some(warnings) = graph_warnings.as_deref_mut() {
                warnings.push(error.to_string());
            } else {
                return Err(error);
            }
        }
        loaded.push(entry);
    }
    select_loaded(root, paths, selected, &loaded)
}
