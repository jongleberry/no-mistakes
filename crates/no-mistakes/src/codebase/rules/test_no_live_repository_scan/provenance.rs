//! Decide whether an enumeration root is bounded test input.
use crate::codebase::dependencies::graph::ResolvedCallSite;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::ts_source::module_facts::arguments::{PathAnchor, PathOrigin, PathValueKind};

pub(super) fn scan_origin<'a>(
    facts: &'a TsFileFacts,
    site: &ResolvedCallSite,
) -> Option<&'a PathOrigin> {
    let arguments = super::super::call_policy::call_argument_values(facts, site.offset)?;
    let origin = arguments.path.as_ref()?;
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
        .map(|(_, origin)| origin)
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    /// Rooted under a fixtures directory or a temporary directory the test owns.
    Allowed,
    /// Provably rooted in the live repository or working directory.
    Live(&'static str),
    /// The root's provenance could not be established.
    Unresolved(&'static str),
}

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

pub(super) fn classify(origin: Option<&PathOrigin>, fixture_dirs: &[&str]) -> Verdict {
    classify_path(origin, fixture_dirs, false)
}

pub(super) fn classify_path(
    origin: Option<&PathOrigin>,
    fixture_dirs: &[&str],
    glob: bool,
) -> Verdict {
    let Some(origin) = origin else {
        return Verdict::Unresolved(
            "the path argument was not recorded (spread argument or unparsed module)",
        );
    };
    if origin.require_scalar && origin.value_kind != PathValueKind::Scalar {
        return Verdict::Unresolved(
            "an escaped path value is not proven to be an immutable scalar",
        );
    }
    if !origin.alternatives.is_empty() {
        let mut result = Verdict::Allowed;
        for atom in origin.atoms() {
            match classify_path(Some(atom), fixture_dirs, glob) {
                verdict @ Verdict::Live(_) => return verdict,
                verdict @ Verdict::Unresolved(_) => result = verdict,
                Verdict::Allowed => {}
            }
        }
        return result;
    }
    if origin.relative {
        return if origin.anchor == PathAnchor::Relative
            && !origin.dynamic
            && !origin.segments.iter().any(|part| part == "..")
        {
            Verdict::Allowed
        } else {
            Verdict::Unresolved("the suffix is not a proven relative path within the owned root")
        };
    }
    if origin.anchor == PathAnchor::Temp && origin.root_tails.is_empty() {
        if glob && origin.unsafe_node_glob_segments {
            return Verdict::Unresolved("the glob can escape the owned temporary directory");
        }
        if origin.segments.iter().any(|segment| segment == "..") {
            return Verdict::Unresolved("the path climbs out of the owned temporary directory");
        }
        return Verdict::Allowed;
    }
    if origin
        .fixed_components(glob)
        .any(|segment| fixture_dirs.contains(&segment.as_str()))
    {
        return Verdict::Allowed;
    }
    match origin.anchor {
        PathAnchor::Module => Verdict::Live("a path under the test module's directory"),
        PathAnchor::Cwd => Verdict::Live("a path under process.cwd()"),
        PathAnchor::Relative => {
            Verdict::Live("a relative path resolved against the working directory")
        }
        PathAnchor::Absolute => Verdict::Live("an absolute path outside any fixtures directory"),
        PathAnchor::SharedTemp => {
            Verdict::Live("the shared temporary directory, which the test does not own")
        }
        PathAnchor::Temp | PathAnchor::Unknown => Verdict::Unresolved(
            "the root is a parameter, mutable binding, or expression this analysis cannot follow",
        ),
    }
}

/// Why one caller argument fails the parameter proof. `None` means the walk
/// may still accept it (an owned root, an env root, or a parameter it can follow).
pub(super) enum ArgBlock {
    Live,
    Omitted,
    Variable,
    Forwarded,
    GlobSyntax,
    GlobSuffix,
}

pub(super) fn missing_block(present: bool) -> ArgBlock {
    match present {
        true => ArgBlock::Variable,
        false => ArgBlock::Omitted,
    }
}

pub(super) fn arg_block(argument: &PathOrigin, fixture_dirs: &[&str]) -> Option<ArgBlock> {
    let climbs = argument.segments.iter().any(|part| part == "..")
        && (argument.param.is_some()
            || argument.environment().is_some()
            || argument.anchor == PathAnchor::Temp);
    if climbs {
        return Some(if argument.param.is_some() {
            ArgBlock::Forwarded
        } else {
            ArgBlock::Variable
        });
    }
    if classify(Some(argument), fixture_dirs) == Verdict::Allowed
        || argument.environment().is_some()
        || argument.param.is_some()
    {
        return None;
    }
    Some(live_or_variable(argument, fixture_dirs))
}

pub(super) fn live_or_variable(argument: &PathOrigin, fixture_dirs: &[&str]) -> ArgBlock {
    match classify(Some(argument), fixture_dirs) {
        Verdict::Live(_) => ArgBlock::Live,
        _ => ArgBlock::Variable,
    }
}
