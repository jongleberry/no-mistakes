use super::{PathOrigin, ResolvedCallSite, TsFactLookup};

pub(super) fn fixture_pattern(
    caller: &ResolvedCallSite,
    index: usize,
    facts: &dyn TsFactLookup,
    fixture_dirs: &[&str],
) -> bool {
    let Some(path) = facts
        .get_ts_facts(&caller.file)
        .and_then(super::super::path_provenance)
        .filter(|p| p.literal_path_args.contains(&(caller.offset, index, None)))
        .and_then(|p| super::super::parameters::unproven_argument(p, caller.offset, index))
    else {
        return false;
    };
    // Check normalized components directly. A native Windows join inserts
    // separators that are not escapes in the individual literal arguments.
    !path.dynamic
        && !path.ambiguous_segments
        && !path.raw_parent_steps
        && path
            .segments
            .iter()
            .all(|part| !part.contains(':') && PathOrigin::is_simple_node_glob(part))
        && path
            .segments
            .iter()
            .take_while(|part| !part.contains(['*', '?']))
            .any(|part| fixture_dirs.contains(&part.as_str()))
}
