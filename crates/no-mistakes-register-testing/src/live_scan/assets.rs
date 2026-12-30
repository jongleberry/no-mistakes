//! Match a live enumeration root against the configured runtime-asset roots.
#[path = "assets/array.rs"]
mod array;

use super::config::RuntimeAsset;
use super::enumerators::{has_flat_traversal, is_glob, uses_glob_root, uses_node_glob_syntax};
use super::owned::path_provenance;
use super::provenance::{raw_scan_origin, unsafe_glob_pattern};
use no_mistakes_core::codebase::dependencies::graph::ResolvedCallSite;
use no_mistakes_core::codebase::rules::call_policy::call_argument_values;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::codebase::ts_source::module_facts::arguments::{
    ArgumentValue, PathAnchor, PathOrigin,
};
use no_mistakes_core::fx::FxHashMap;
use no_mistakes_invocation::RepoPath;
pub(super) use no_mistakes_rules_testing::test_no_live_repository_scan::assets::{
    contains, scan_base,
};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
pub(super) struct AssetPaths<'a> {
    root: &'a Path,
    canonical_root: OnceLock<Option<PathBuf>>,
    resolved: Mutex<FxHashMap<PathBuf, Option<PathBuf>>>,
}

impl<'a> AssetPaths<'a> {
    pub(super) fn new(root: &'a Path) -> Self {
        Self {
            root,
            canonical_root: OnceLock::new(),
            resolved: Mutex::default(),
        }
    }

    pub(super) fn covers(
        &self,
        origin: &PathOrigin,
        site: &ResolvedCallSite,
        facts: Option<&TsFileFacts>,
        assets: &[RuntimeAsset],
    ) -> bool {
        if assets.is_empty()
            || !has_flat_traversal(
                site,
                facts.and_then(|facts| call_argument_values(facts, site.offset)),
                facts,
            )
        {
            return false;
        }
        let glob = is_glob(site);
        if glob
            && !super::enumerators::is_import_meta_glob(site)
            && !super::enumerators::uses_glob_cwd(site)
        {
            // A second target may open a wildcard as a literal directory.
            return false;
        }
        if unsafe_glob_pattern(Some(origin), site, self.root) {
            return false;
        }
        let node_glob = glob && uses_node_glob_syntax(site);
        if glob
            && uses_glob_root(site)
            && !facts.is_some_and(|facts| preserves_glob_root(facts, site.offset))
        {
            return false;
        }
        origin.atoms().iter().all(|atom| {
            let Some(base) = scan_base(atom, self.root, &site.file, glob, node_glob) else {
                return false;
            };
            assets.iter().any(|asset| {
                contains(&asset.root, &base)
                    && (!glob || !asset.root.contains(['*', '?']))
                    && self
                        .resolved
                        .lock()
                        .expect("asset path cache")
                        .get(&base)
                        .and_then(Option::as_deref)
                        .is_some_and(|real| contains(&asset.root, real))
            })
        })
    }
}

mod prepare;

fn preserves_glob_root(facts: &TsFileFacts, offset: u32) -> bool {
    if raw_scan_origin(facts, offset).is_some_and(|pattern| {
        pattern.atoms().iter().all(|atom| {
            atom.anchor == PathAnchor::Relative && !atom.dynamic && !atom.inexact_components
        })
    }) {
        return true;
    }
    let Some(arguments) = call_argument_values(facts, offset) else {
        return false;
    };
    if arguments.spread_from.is_some_and(|index| index <= 1) {
        return false;
    }
    match arguments.values.get(1) {
        None => true,
        Some(ArgumentValue::Object(options)) => {
            !options.contains_key("root") || absent_option(facts, offset, Some("root"))
        }
        Some(ArgumentValue::Unknown) => absent_option(facts, offset, None),
        _ => false,
    }
}

pub(super) fn absent_option(facts: &TsFileFacts, offset: u32, member: Option<&str>) -> bool {
    path_provenance(facts)
        .and_then(|paths| paths.absent_or_non_finite_args.get(&offset))
        .is_some_and(|places| {
            places
                .iter()
                .any(|(index, key)| *index == 1 && key.as_deref() == member)
        })
}
