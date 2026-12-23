use super::{
    modules::{declared_file, ParsedFile},
    syntax, Package,
};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

pub(super) fn find_owner<'a>(
    path: &'a Path,
    target_owners: &'a FxHashMap<PathBuf, Vec<PathBuf>>,
    crates: &FxHashMap<PathBuf, Package>,
) -> Option<&'a Path> {
    if let Some(owners) = target_owners.get(path) {
        // A file that several packages compile has no single owner.
        return match owners.as_slice() {
            [owner] => Some(owner),
            _ => None,
        };
    }
    path.ancestors()
        .find(|ancestor| crates.contains_key(*ancestor))
}

pub(super) fn record_owner(
    owners: &mut FxHashMap<PathBuf, Vec<PathBuf>>,
    file: PathBuf,
    owner: &Path,
) {
    let recorded = owners.entry(file).or_default();
    if !recorded.iter().any(|existing| existing == owner) {
        recorded.push(owner.to_path_buf());
    }
}

pub(super) struct OwnershipInput<'a, 'b> {
    pub(super) files: &'a [PathBuf],
    pub(super) inventory: &'a PathSet,
    pub(super) roots: &'b PathSet,
    pub(super) external: &'b [(PathBuf, PathBuf)],
    pub(super) raw: &'b FxHashMap<PathBuf, toml::Value>,
    pub(super) packages: &'a FxHashMap<PathBuf, Package>,
}

fn parse(file: &Path, sources: &SourceStore) -> Option<syntax::Parsed> {
    if let Some(parsed) = sources.take_rust_projection(file) {
        return parsed.map(|projection| projection.0);
    }
    let source = sources.read_path(file).ok()?;
    sources.record_rust_parse();
    let syntax = syn::parse_file(&source);
    if let Err(error) = &syntax {
        sources.record_rust_parse_error_line(file, error.span().start().line);
    }
    if let Some(plan) = sources.rust_scans.get() {
        plan.project(file, syntax.as_ref());
    }
    syntax.ok().as_ref().map(syntax::project)
}

mod owned_files;
pub(super) use owned_files::owned_files;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
