use super::{
    super::{GlobArrayPattern, PathValueKind},
    PathAnchor, PathOrigin,
};

impl PathOrigin {
    pub fn unknown() -> Self {
        Self {
            value_kind: PathValueKind::Unknown,
            require_scalar: false,
            relative: false,
            nullish: false,
            anchor: PathAnchor::Unknown,
            segments: Vec::new(),
            dynamic: true,
            known_join_suffix: 0,
            glob_cwd_len: None,
            ambiguous_segments: false,
            raw_parent_steps: false,
            unsafe_glob_segments: false,
            unsafe_node_glob_segments: false,
            inexact_components: false,
            parameter_parent: false,
            glob_array_pattern: GlobArrayPattern::None,
            env: None,
            env_diagnostic: None,
            captured_getter: None,
            captured_env: None,
            getter: None,
            root_tails: Vec::new(),
            param: None,
            param_member: None,
            param_owner: None,
            owner_line: None,
            reassigned_at: None,
            alternatives: Vec::new(),
            param_default: None,
        }
    }

    pub(super) fn anchored(anchor: PathAnchor) -> Self {
        Self {
            value_kind: PathValueKind::Scalar,
            require_scalar: false,
            relative: false,
            nullish: false,
            anchor,
            segments: Vec::new(),
            dynamic: false,
            known_join_suffix: 0,
            glob_cwd_len: None,
            ambiguous_segments: false,
            raw_parent_steps: false,
            unsafe_glob_segments: false,
            unsafe_node_glob_segments: false,
            inexact_components: false,
            parameter_parent: false,
            glob_array_pattern: GlobArrayPattern::None,
            env: None,
            env_diagnostic: None,
            captured_getter: None,
            captured_env: None,
            getter: None,
            root_tails: Vec::new(),
            param: None,
            param_member: None,
            param_owner: None,
            owner_line: None,
            reassigned_at: None,
            alternatives: Vec::new(),
            param_default: None,
        }
    }

    pub(super) fn literal(text: &str) -> Self {
        let absolute = text.starts_with(['/', '\\']) || text.as_bytes().get(1) == Some(&b':');
        let mut origin = Self {
            value_kind: PathValueKind::Scalar,
            require_scalar: false,
            relative: false,
            nullish: false,
            anchor: if absolute {
                PathAnchor::Absolute
            } else {
                PathAnchor::Relative
            },
            segments: Vec::new(),
            dynamic: false,
            known_join_suffix: 0,
            glob_cwd_len: None,
            ambiguous_segments: false,
            raw_parent_steps: text.split(['/', '\\']).any(|part| part == ".."),
            unsafe_glob_segments: false,
            unsafe_node_glob_segments: false,
            inexact_components: false,
            parameter_parent: false,
            glob_array_pattern: GlobArrayPattern::None,
            env: None,
            env_diagnostic: None,
            captured_getter: None,
            captured_env: None,
            getter: None,
            root_tails: Vec::new(),
            param: None,
            param_member: None,
            param_owner: None,
            owner_line: None,
            reassigned_at: None,
            alternatives: Vec::new(),
            param_default: None,
        };
        let mut parts = text
            .split(['/', '\\'])
            .filter(|part| !part.is_empty() && *part != ".");
        origin.extend(parts.by_ref().take(32));
        origin.dynamic = parts.next().is_some();
        origin.inexact_components = origin.dynamic;
        origin.ambiguous_segments = text.contains('\\');
        origin.unsafe_node_glob_segments = !Self::is_simple_node_glob(text);
        origin.unsafe_glob_segments = origin.unsafe_node_glob_segments || text.contains(['(', ')']);
        origin
    }

    pub(super) fn mark_inexact(&mut self) {
        self.inexact_components = true;
        self.known_join_suffix = 0;
        for atom in &mut self.alternatives {
            atom.mark_inexact();
        }
    }

    pub(super) fn with_value_kind(mut self, kind: PathValueKind) -> Self {
        self.value_kind = kind;
        for atom in &mut self.alternatives {
            atom.value_kind = kind;
        }
        self
    }

    pub(super) fn parent(mut self, native_dirname: bool) -> Self {
        if !self.alternatives.is_empty() {
            return Self::alternatives(
                self.atoms()
                    .iter()
                    .map(|atom| atom.clone().parent(native_dirname))
                    .collect(),
            );
        }
        self.parameter_parent = native_dirname
            && self.value_kind == PathValueKind::Unknown
            && self.param.is_some()
            && self.segments.is_empty();
        self.known_join_suffix = 0;
        if self.segments.last().is_some_and(|last| last != "..") {
            self.segments.pop();
        } else if self.anchor == PathAnchor::Temp
            || self.param.is_some()
            || self.environment().is_some()
        {
            self.segments.push("..".to_owned());
        } else if matches!(self.anchor, PathAnchor::Module | PathAnchor::Cwd) {
            // The module anchor can describe a directory or a file reference.
            self.mark_inexact();
        }
        self
    }

    /// Add components, resolving `..` so `fixtures/../src` is not a fixture path.
    pub(super) fn extend<'s>(&mut self, parts: impl IntoIterator<Item = &'s str>) {
        for part in parts {
            if part == ".." && self.segments.last().is_some_and(|last| last != "..") {
                self.segments.pop();
            } else {
                self.segments.push(part.to_owned());
            }
        }
    }

    pub(super) fn append_single(mut self, tail: Self) -> Self {
        self.parameter_parent = false;
        self.known_join_suffix = 0;
        self.ambiguous_segments |= tail.ambiguous_segments;
        self.raw_parent_steps |= tail.raw_parent_steps;
        self.unsafe_glob_segments |= tail.unsafe_glob_segments;
        self.unsafe_node_glob_segments |= tail.unsafe_node_glob_segments;
        self.inexact_components |= tail.inexact_components;
        if (self.getter.is_some()
            || self.environment().is_some()
            || self.anchor == PathAnchor::Temp)
            && (tail.dynamic || tail.anchor != PathAnchor::Relative)
        {
            self.root_tails.push(tail.clone());
        }
        self.dynamic |=
            tail.dynamic || !matches!(tail.anchor, PathAnchor::Relative | PathAnchor::Absolute);
        self.extend(tail.segments.iter().map(String::as_str));
        self
    }
}
