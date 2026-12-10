//! Match a live enumeration root against the configured runtime-asset roots.
use super::config::RuntimeAsset;
use super::enumerators::{is_glob, uses_glob_root};
use super::owned::path_provenance;
use super::provenance::raw_scan_origin;
use crate::codebase::dependencies::graph::ResolvedCallSite;
use crate::codebase::rules::call_policy::call_argument_values;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::ts_source::module_facts::arguments::{ArgumentValue, PathAnchor, PathOrigin};
use no_mistakes_invocation::platform::path::is_windows_host;
use std::path::Path;

fn parts(path: &Path) -> Vec<String> {
    no_mistakes_invocation::RepoPath::slash_portable_cow(path)
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .map(str::to_owned)
        .collect()
}

/// The declared asset root that wholly contains the enumerated path, if any.
///
/// A path with a non-literal component, or one that climbs out of the
/// repository, is never matched: the declaration names a tree, not a guess.
pub(super) fn declared<'o>(
    origin: &PathOrigin,
    root: &Path,
    file: &Path,
    assets: &'o [RuntimeAsset],
) -> Option<&'o RuntimeAsset> {
    if origin.dynamic
        || origin.inexact_components
        || origin.raw_parent_steps
        || (origin.ambiguous_segments && !is_windows_host())
        || origin.env.is_some()
        || origin.param.is_some()
    {
        return None;
    }
    let mut path = match origin.anchor {
        PathAnchor::Module => parts(file.parent()?.strip_prefix(root).ok()?),
        PathAnchor::Cwd | PathAnchor::Relative | PathAnchor::Absolute => Vec::new(),
        _ => return None,
    };
    let segments = if origin.anchor == PathAnchor::Absolute {
        origin.segments.strip_prefix(parts(root).as_slice())?
    } else {
        &origin.segments
    };
    for segment in segments {
        if segment == ".." {
            path.pop()?;
        } else {
            path.push(segment.clone());
        }
    }
    assets
        .iter()
        .find(|asset| path.starts_with(&parts(Path::new(&asset.root))))
}

pub(super) fn covers(
    origin: &PathOrigin,
    site: &ResolvedCallSite,
    facts: Option<&TsFileFacts>,
    root: &Path,
    assets: &[RuntimeAsset],
) -> bool {
    let Some(asset) = declared(origin, root, &site.file, assets) else {
        return false;
    };
    !is_glob(site)
        || (!origin.unsafe_glob_segments
            && !asset.root.contains(['*', '?'])
            && (!uses_glob_root(site) || facts.is_some_and(|facts| preserves_glob_root(facts, site.offset))))
}

fn preserves_glob_root(facts: &TsFileFacts, offset: u32) -> bool {
    if raw_scan_origin(facts, offset).is_some_and(|pattern| {
        pattern.atoms().iter().all(|atom| atom.anchor == PathAnchor::Relative && !atom.dynamic && !atom.inexact_components)
    }) {
        return true;
    }
    let Some(arguments) = call_argument_values(facts, offset) else {
        return false;
    };
    if arguments.spread_from.is_some_and(|index| index <= 1) {
        return false;
    }
    let absent = |member| {
        path_provenance(facts)
            .and_then(|paths| paths.absent_or_non_finite_args.get(&offset))
            .is_some_and(|places| {
                places.iter().any(|(index, key)| *index == 1 && key.as_deref() == member)
            })
    };
    match arguments.values.get(1) {
        None => true,
        Some(ArgumentValue::Object(options)) => !options.contains_key("root") || absent(Some("root")),
        Some(ArgumentValue::Unknown) => absent(None),
        _ => false,
    }
}
