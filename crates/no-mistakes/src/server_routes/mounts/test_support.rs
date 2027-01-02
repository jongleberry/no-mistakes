use super::{resolve_mounts_with_resolver, ResolvedMount};
use crate::codebase::ts_resolver::ImportResolver;
use crate::server_routes::model::FileFactsMap;
use std::path::Path;

pub(crate) fn resolve_mounts(facts: &FileFactsMap) -> Vec<ResolvedMount> {
    resolve_with_index(facts, &mut Default::default())
}

pub(crate) fn resolve_with_index<'a>(
    facts: &'a FileFactsMap,
    imports: &mut crate::server_routes::hono_imports::ImportIndex<'a>,
) -> Vec<ResolvedMount> {
    let visible = facts.keys().cloned().collect::<crate::fx::PathSet>();
    let root = facts
        .keys()
        .filter_map(|path| path.parent())
        .min_by_key(|path| path.components().count())
        .unwrap_or(Path::new(""));
    let tsconfig = crate::codebase::ts_resolver::TsConfig {
        dir: root.to_path_buf(),
        paths_dir: root.to_path_buf(),
        paths: Vec::new(),
        base_url: None,
    };
    let resolver = ImportResolver::new(&tsconfig).with_visible(&visible);
    resolve_mounts_with_resolver(facts, imports, &resolver, |_, _, _| {})
}
