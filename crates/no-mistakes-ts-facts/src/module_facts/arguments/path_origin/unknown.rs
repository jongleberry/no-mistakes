use super::PathOrigin;
use std::sync::Arc;

impl PathOrigin {
    /// Whether every field holds what [`PathOrigin::unknown`] gives it.
    ///
    /// Equality leaves out the fields that only explain a finding, so an origin can
    /// equal `unknown()` and still name an environment variable or a getter.
    fn is_plain_unknown(&self) -> bool {
        let unknown = Self::unknown();
        // No `..`: a new field does not compile until it is listed, and so compared.
        macro_rules! every_field_matches {
            ($($field:ident),+ $(,)?) => {{
                let Self { $($field),+ } = self;
                $(*$field == unknown.$field)&&+
            }};
        }
        every_field_matches!(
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
            env_diagnostic,
            captured_getter,
            getter,
            root_tails,
            captured_env,
            param,
            param_member,
            param_owner,
            owner_line,
            reassigned_at,
            alternatives,
            param_default,
        )
    }
}

impl super::super::AliasSafety {
    /// Most call arguments are not paths, so a file keeps one unknown origin for all of them.
    pub(in super::super) fn share_origin(&mut self, origin: PathOrigin) -> Arc<PathOrigin> {
        if !origin.is_plain_unknown() {
            return Arc::new(origin);
        }
        Arc::clone(self.unknown_origin.get_or_insert_with(|| Arc::new(origin)))
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "unknown_tests.rs"]
mod tests;
