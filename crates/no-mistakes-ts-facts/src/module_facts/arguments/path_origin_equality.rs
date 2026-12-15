use super::{PathAnchor, PathDefault, PathOrigin, PathValueKind, SuffixChoice};
use std::hash::{Hash, Hasher};

#[derive(PartialEq, Eq, Hash)]
struct Proof<'a> {
    value_kind: &'a PathValueKind,
    require_scalar: &'a bool,
    relative: &'a bool,
    nullish: &'a bool,
    temp_identity: (&'a [u32], &'a [u32]),
    suffix_choice: Option<&'a SuffixChoice>,
    anchor: &'a PathAnchor,
    segments: &'a Vec<String>,
    dynamic: &'a bool,
    known_join_suffix: &'a usize,
    module_glob_parents: &'a Option<usize>,
    glob_cwd_len: &'a Option<usize>,
    ambiguous_segments: &'a bool,
    raw_parent_steps: &'a bool,
    unsafe_glob_segments: &'a bool,
    unsafe_node_glob_segments: &'a bool,
    inexact_components: &'a bool,
    opaque_url_components: &'a bool,
    url_query_or_fragment: &'a bool,
    glob_match_base: &'a bool,
    has_path_separator: &'a bool,
    trailing_path_separator: &'a bool,
    parameter_parent: &'a bool,
    glob_array_pattern: &'a super::GlobArrayPattern,
    env: &'a Option<String>,
    captured_env: &'a Option<Box<super::CapturedEnv>>,
    getter: &'a Option<u32>,
    root_tails: &'a Vec<PathOrigin>,
    param: &'a Option<usize>,
    param_member: &'a Option<String>,
    param_owner: &'a Option<u32>,
    owner_line: &'a Option<u32>,
    reassigned_at: &'a Option<u32>,
    alternatives: &'a Vec<PathOrigin>,
    param_default: &'a Option<PathDefault>,
}

impl PathOrigin {
    // A shared suffix can narrow a later link, but it does not make
    // otherwise identical paths consume separate alternative slots.
    pub(super) fn same_path(&self, other: &Self) -> bool {
        let mut left = self.proof();
        let mut right = other.proof();
        left.suffix_choice = None;
        right.suffix_choice = None;
        left == right
    }

    fn proof(&self) -> Proof<'_> {
        let Self {
            value_kind,
            require_scalar,
            relative,
            nullish,
            temp_sites,
            temp_choice,
            suffix_choice,
            anchor,
            segments,
            dynamic,
            known_join_suffix,
            module_glob_parents,
            glob_cwd_len,
            ambiguous_segments,
            raw_parent_steps,
            unsafe_glob_segments,
            unsafe_node_glob_segments,
            inexact_components,
            opaque_url_components,
            url_query_or_fragment,
            glob_match_base,
            has_path_separator,
            trailing_path_separator,
            parameter_parent,
            glob_array_pattern,
            env,
            captured_env,
            getter,
            root_tails,
            param,
            param_member,
            param_owner,
            owner_line,
            reassigned_at,
            alternatives,
            param_default,
            env_diagnostic: _,
            captured_getter: _,
        } = self;
        Proof {
            value_kind,
            require_scalar,
            relative,
            nullish,
            temp_identity: (temp_sites, temp_choice),
            suffix_choice: Some(suffix_choice),
            anchor,
            segments,
            dynamic,
            known_join_suffix,
            module_glob_parents,
            glob_cwd_len,
            ambiguous_segments,
            raw_parent_steps,
            unsafe_glob_segments,
            unsafe_node_glob_segments,
            inexact_components,
            opaque_url_components,
            url_query_or_fragment,
            glob_match_base,
            has_path_separator,
            trailing_path_separator,
            parameter_parent,
            glob_array_pattern,
            env,
            captured_env,
            getter,
            root_tails,
            param,
            param_member,
            param_owner,
            owner_line,
            reassigned_at,
            alternatives,
            param_default,
        }
    }
}

impl PartialEq for PathOrigin {
    fn eq(&self, other: &Self) -> bool {
        self.proof() == other.proof()
    }
}

impl Eq for PathOrigin {}

impl Hash for PathOrigin {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.proof().hash(state);
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "path_origin_equality_tests.rs"]
mod tests;
