use super::{is_nextjs_api_route, RULE_ID};
use anyhow::{bail, Result};
use std::path::{Path, PathBuf};

pub struct RouteFacts<'a> {
    pub source: Option<&'a str>,
    pub parse_error: bool,
}

#[derive(Debug)]
pub struct Route<'a> {
    pub path: &'a Path,
    pub source: &'a str,
}

/// Only request facts for route candidates, before per-application filtering.
pub fn collect_routes<'a>(
    files: &'a [PathBuf],
    target_roots: &[PathBuf],
    lookup: impl Fn(&Path) -> Option<RouteFacts<'a>>,
) -> Result<Vec<Route<'a>>> {
    let mut items = Vec::new();
    for path in files {
        if !is_nextjs_api_route(path, target_roots) {
            continue;
        }
        let Some(facts) = lookup(path) else {
            continue;
        };
        if facts.parse_error {
            continue;
        }
        let Some(source) = facts.source else {
            bail!("{} requires source facts for {}", RULE_ID, path.display());
        };
        items.push(Route { path, source });
    }
    Ok(items)
}
