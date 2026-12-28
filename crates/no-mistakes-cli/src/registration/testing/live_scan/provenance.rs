//! Decide whether an enumeration root is bounded test input.
use no_mistakes_core::codebase::dependencies::graph::ResolvedCallSite;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::codebase::ts_source::module_facts::arguments::{PathAnchor, PathOrigin};

fn standard_scan_origin<'a>(
    facts: &'a TsFileFacts,
    site: &ResolvedCallSite,
) -> Option<&'a PathOrigin> {
    let arguments =
        no_mistakes_core::codebase::rules::call_policy::call_argument_values(facts, site.offset)?;
    let origin = arguments.path.as_deref()?;
    if super::enumerators::node_callback_glob(site, facts) && arguments.spread_from.is_none() {
        let paths = super::owned::path_provenance(facts)?;
        return paths
            .callback_arrays
            .get(&site.offset)
            .or_else(|| raw_scan_origin(facts, site.offset));
    }
    // Dynamic scope poisoning also marks a spread at argument zero.
    if super::enumerators::is_import_meta_glob(site)
        || super::enumerators::uses_glob_cwd(site)
        || (arguments.spread_from == Some(0) && origin == &PathOrigin::unknown())
    {
        return Some(origin);
    }
    raw_scan_origin(facts, site.offset)
}

pub(super) fn scan_origin<'a>(
    facts: &'a TsFileFacts,
    site: &ResolvedCallSite,
) -> Option<&'a PathOrigin> {
    // The constructor and scan start at the same byte. The per-offset
    // argument values may describe the constructor, but arg_paths is keyed
    // only by calls and therefore holds the directory passed to scanSync.
    if super::enumerators::is_bun_glob_scan(site) {
        let paths = facts
            .module_bindings
            .as_deref()?
            .path_provenance
            .as_deref()?;
        if paths.dynamic_scope {
            return None;
        }
        return raw_scan_origin(facts, site.offset);
    }
    standard_scan_origin(facts, site)
}

pub(super) fn raw_scan_origin(facts: &TsFileFacts, offset: u32) -> Option<&PathOrigin> {
    let module = facts.module_bindings.as_deref()?;
    let paths = module.path_provenance.as_deref()?;
    paths
        .arg_paths
        .get(&offset)
        .into_iter()
        .chain(paths.arg_unproven.get(&offset))
        .flatten()
        .find(|(index, _)| *index == 0)
        .map(|(_, origin)| origin.as_ref())
}

pub(super) use no_mistakes_rules_testing::test_no_live_repository_scan::provenance::{
    arg_block, classify, classify_path, live_or_variable, missing_block, ArgBlock, Verdict,
};
pub(super) fn classify_scan(
    origin: Option<&PathOrigin>,
    site: &ResolvedCallSite,
    fixture_dirs: &[&str],
    root: &std::path::Path,
) -> Verdict {
    if super::enumerators::is_import_meta_glob(site)
        && origin.is_some_and(|origin| origin.anchor == PathAnchor::Absolute)
    {
        return Verdict::Live("a path under the Vite project root");
    }
    let unsafe_pattern = unsafe_glob_pattern(origin, site, root);
    let module_glob = scan_directory(origin, site, root).is_some();
    let verdict = classify_path(
        origin,
        fixture_dirs,
        !unsafe_pattern && super::enumerators::is_glob(site),
    );
    let module_escape = module_glob && matches!(verdict, Verdict::Unresolved(_));
    if unsafe_pattern && (verdict == Verdict::Allowed || module_escape) {
        return Verdict::Live(
            "a glob pattern whose traversal cannot be proven to stay within its base",
        );
    }
    verdict
}

#[path = "module_pattern.rs"]
mod pattern;
pub(super) use pattern::{
    module_pattern, ownership_glob_safe, scan_directory, unsafe_glob_pattern, GlobWrite, GLOB_FIX,
};
