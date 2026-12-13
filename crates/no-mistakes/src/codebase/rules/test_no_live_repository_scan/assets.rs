//! Match a live enumeration root against the configured runtime-asset roots.
#[path = "assets/array.rs"]
mod array;

use super::config::RuntimeAsset;
use super::enumerators::{has_flat_traversal, is_glob, uses_glob_root, uses_node_glob_syntax};
use super::owned::path_provenance;
use super::provenance::{raw_scan_origin, unsafe_glob_pattern};
use crate::codebase::dependencies::graph::ResolvedCallSite;
use crate::codebase::rules::call_policy::call_argument_values;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::ts_source::module_facts::arguments::{ArgumentValue, PathAnchor, PathOrigin};
use crate::fx::FxHashMap;
use no_mistakes_invocation::platform::path::is_windows_host;
use no_mistakes_invocation::RepoPath;
use std::cell::OnceCell;
use std::path::{Path, PathBuf};

fn parts(path: &Path) -> Vec<String> {
    RepoPath::slash_portable_cow(path)
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .map(str::to_owned)
        .collect()
}

pub(super) fn contains(root: &str, path: &Path) -> bool {
    let root = Path::new(root);
    path.starts_with(root.strip_prefix(".").unwrap_or(root))
}

/// Project the fixed base of a scan with a working-directory-independent anchor.
pub(super) fn scan_base(
    origin: &PathOrigin,
    root: &Path,
    file: &Path,
    glob: bool,
    node_glob: bool,
) -> Option<PathBuf> {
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
        PathAnchor::Absolute => Vec::new(),
        _ => return None,
    };
    let segments = if origin.anchor == PathAnchor::Absolute {
        origin.segments.strip_prefix(parts(root).as_slice())?
    } else {
        &origin.segments
    };
    for (index, segment) in segments.iter().enumerate() {
        if glob && segment.contains(['*', '?']) {
            // A wildcard directory can follow links beyond the canonicalized prefix.
            if index + 1 < segments.len()
                || segment == "**"
                || (!node_glob && segment.contains("**"))
            {
                return None;
            }
            break;
        }
        if segment == ".." {
            path.pop()?;
        } else {
            path.push(segment.clone());
        }
    }
    Some(PathBuf::from(path.join("/")))
}

pub(super) struct AssetPaths<'a> {
    root: &'a Path,
    canonical_root: OnceCell<Option<PathBuf>>,
    resolved: FxHashMap<PathBuf, Option<PathBuf>>,
}

impl<'a> AssetPaths<'a> {
    pub(super) fn new(root: &'a Path) -> Self {
        Self {
            root,
            canonical_root: OnceCell::new(),
            resolved: FxHashMap::default(),
        }
    }

    pub(super) fn covers(
        &mut self,
        origin: &PathOrigin,
        site: &ResolvedCallSite,
        facts: Option<&TsFileFacts>,
        assets: &[RuntimeAsset],
    ) -> bool {
        if assets.is_empty()
            || !has_flat_traversal(
                site,
                facts.and_then(|facts| call_argument_values(facts, site.offset)),
                facts.is_some_and(|facts| absent_option(facts, site.offset, None)),
            )
        {
            return false;
        }
        let glob = is_glob(site);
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
                        .resolved_base(&base)
                        .is_some_and(|real| contains(&asset.root, real))
            })
        })
    }

    fn resolved_base(&mut self, base: &Path) -> Option<&Path> {
        let root = self
            .canonical_root
            .get_or_init(|| self.root.canonicalize().ok())
            .as_deref()?;
        // Resolve each candidate once, including missing paths and escaping links.
        self.resolved
            .entry(base.to_owned())
            .or_insert_with(|| {
                let resolved = RepoPath::resolve_native_path(root, base)
                    .canonicalize()
                    .ok()?;
                Some(resolved.strip_prefix(root).ok()?.to_owned())
            })
            .as_deref()
    }
}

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

fn absent_option(facts: &TsFileFacts, offset: u32, member: Option<&str>) -> bool {
    path_provenance(facts)
        .and_then(|paths| paths.absent_or_non_finite_args.get(&offset))
        .is_some_and(|places| {
            places
                .iter()
                .any(|(index, key)| *index == 1 && key.as_deref() == member)
        })
}
