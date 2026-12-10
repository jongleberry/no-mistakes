//! Match a live enumeration root against the configured runtime-asset roots.
use super::config::RuntimeAsset;
use super::enumerators::{is_glob, simple_glob_pattern};
use crate::codebase::dependencies::graph::ResolvedCallSite;
use crate::codebase::rules::call_policy::call_argument_values;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::ts_source::module_facts::arguments::ArgumentValue;
use crate::codebase::ts_source::module_facts::arguments::{PathAnchor, PathOrigin};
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
    if origin.dynamic || origin.ambiguous_segments || origin.env.is_some() || origin.param.is_some()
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
    origin: Option<&PathOrigin>,
    facts: Option<&TsFileFacts>,
    site: &ResolvedCallSite,
    root: &Path,
    assets: &[RuntimeAsset],
) -> bool {
    let Some(asset) = origin.and_then(|origin| declared(origin, root, &site.file, assets)) else {
        return false;
    };
    if !is_glob(site) {
        return true;
    }
    let pattern = facts
        .and_then(|facts| call_argument_values(facts, site.offset))
        .and_then(|arguments| arguments.values.first());
    !asset.root.contains(['*', '?'])
        && matches!(pattern, Some(ArgumentValue::Scalar(serde_json::Value::String(value)))
            if simple_glob_pattern(value))
}
