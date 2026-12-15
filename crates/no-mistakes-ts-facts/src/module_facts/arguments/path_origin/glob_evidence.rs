//! Pattern safety before and after verified runtime normalization.
use super::{
    super::GlobArrayPattern, match_base::apply_match_base, PathAnchor, PathOrigin, Projector,
};
use oxc_ast::ast::Expression;

impl<'a> Projector<'a, '_> {
    pub(super) fn project_glob_array_element(
        &mut self,
        expression: Option<&Expression<'a>>,
        cwd: Result<Option<PathOrigin>, CwdError>,
        match_base: bool,
    ) -> PathOrigin {
        let role = match expression.map(Expression::get_inner_expression) {
            Some(Expression::StringLiteral(text)) => {
                literal_glob_role(&crate::ast::js_literal(text))
            }
            _ => GlobArrayPattern::Include,
        };
        let origin = self.array_glob_pattern(expression);
        let origin = apply_match_base(origin, match_base);
        let mut projected = apply_glob_cwd(origin, cwd);
        let atoms = if projected.alternatives.is_empty() {
            std::slice::from_mut(&mut projected)
        } else {
            &mut projected.alternatives
        };
        for atom in atoms {
            if atom.glob_array_pattern != GlobArrayPattern::Parameter {
                atom.glob_array_pattern = role;
            }
        }
        projected
    }

    pub(super) fn array_cwd(&mut self, value: &Expression<'a>, cwd: &PathOrigin) -> bool {
        if cwd.param.is_some() {
            return matches!(value.get_inner_expression(),
                Expression::Identifier(id) if self.param_origin(id).is_some());
        }
        cwd.atoms()
            .iter()
            .all(|path| !path.dynamic && !path.inexact_components && path.root_tails.is_empty())
    }

    fn array_glob_pattern(&mut self, expression: Option<&Expression<'a>>) -> PathOrigin {
        let Some(expression) = expression else {
            return PathOrigin::unknown();
        };
        let origin = self.path_of(expression);
        if origin.alternatives.is_empty() {
            return array_pattern_atom(origin);
        }
        PathOrigin::alternatives(
            origin
                .alternatives
                .into_iter()
                .map(array_pattern_atom)
                .collect(),
        )
    }
}

fn literal_glob_role(pattern: &str) -> GlobArrayPattern {
    // Brace expansion and escape handling can change the prefix before fast-glob
    // separates includes from exclusions.
    if !pattern.starts_with('!') || pattern.starts_with("!(") || pattern.contains(['{', '}', '\\'])
    {
        return GlobArrayPattern::Include;
    }
    if pattern.contains('/') {
        GlobArrayPattern::Exclusion
    } else {
        GlobArrayPattern::BasenameExclusion
    }
}

fn array_pattern_atom(mut pattern: PathOrigin) -> PathOrigin {
    // An inexact expression or a runtime suffix needs its own glob syntax proof.
    if pattern.inexact_components || !pattern.root_tails.is_empty() {
        let module_anchor = pattern.anchor == PathAnchor::Module
            && !pattern.opaque_url_components
            && !pattern.url_query_or_fragment;
        let parents = pattern.segments.iter().position(|part| part != "..");
        let parents = parents.unwrap_or(pattern.segments.len());
        let module_parents = module_anchor.then_some(parents);
        return PathOrigin {
            module_glob_parents: module_parents,
            ..PathOrigin::unknown()
        };
    }
    if pattern.param.is_some() {
        if !pattern.segments.is_empty() || pattern.parameter_parent {
            return PathOrigin::unknown();
        }
        // Mark the pattern before applying cwd, which can have its own parameter.
        pattern.glob_array_pattern = GlobArrayPattern::Parameter;
    }
    pattern
}

impl PathOrigin {
    pub(super) fn normalized_parent_steps(&mut self) {
        self.raw_parent_steps = false;
        for atom in &mut self.alternatives {
            atom.raw_parent_steps = false;
        }
    }

    /// Safe glob syntax before path normalization can remove components.
    pub fn is_simple_glob(pattern: &str) -> bool {
        Self::is_simple_node_glob(pattern) && !pattern.contains(['(', ')'])
    }

    /// Node treats parentheses without an extglob operator as literal.
    pub fn is_simple_node_glob(pattern: &str) -> bool {
        Self::is_simple_node_glob_part(pattern, true)
    }

    fn is_simple_node_glob_part(pattern: &str, leading: bool) -> bool {
        (!leading || !pattern.starts_with('!'))
            && !pattern.contains(['\\', '{', '}', '[', ']'])
            && !pattern
                .as_bytes()
                .windows(2)
                .any(|pair| pair[1] == b'(' && matches!(pair[0], b'?' | b'*' | b'+' | b'@' | b'!'))
            && !pattern.split('/').any(|part| part == "..")
    }

    pub(super) fn clear_glob_syntax(&mut self) {
        self.glob_cwd_len = Some(self.segments.len());
        self.unsafe_glob_segments = false;
        self.unsafe_node_glob_segments = false;
        for atom in &mut self.alternatives {
            atom.clear_glob_syntax();
        }
    }

    pub(super) fn normalize_glob_evidence(&mut self) {
        for atom in if self.alternatives.is_empty() {
            std::slice::from_mut(self)
        } else {
            &mut self.alternatives
        } {
            if atom.anchor == PathAnchor::Relative {
                // Native normalization can remove every separator that cancellation
                // or a leading `./` contributed, even when the source pieces had one.
                atom.has_path_separator = !atom.dynamic
                    && !atom.inexact_components
                    && !atom.ambiguous_segments
                    && (atom.segments.len() > 1 || atom.trailing_path_separator);
            }
            if atom.anchor == PathAnchor::Relative
                && !atom.dynamic
                && !atom.inexact_components
                && !atom.ambiguous_segments
                && (atom.segments.len() <= 1
                    || !no_mistakes_invocation::platform::path::is_windows_host())
            {
                // Only a verified runtime normalization may replace the raw pattern evidence.
                atom.unsafe_node_glob_segments =
                    atom.segments.iter().enumerate().any(|(index, segment)| {
                        segment.contains(':')
                            || !Self::is_simple_node_glob_part(segment, index == 0)
                    });
                atom.unsafe_glob_segments = atom.unsafe_node_glob_segments
                    || atom
                        .segments
                        .iter()
                        .any(|segment| segment.contains(['(', ')']));
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum CwdError {
    Inexact,
    Unknown,
}

pub(super) fn apply_glob_cwd(
    mut pattern: PathOrigin,
    cwd: Result<Option<PathOrigin>, CwdError>,
) -> PathOrigin {
    if pattern.anchor != PathAnchor::Relative {
        return pattern;
    }
    match cwd {
        Ok(Some(cwd)) => cwd.glob_cwd_append(pattern),
        Err(CwdError::Inexact) => {
            pattern.mark_inexact();
            pattern
        }
        Err(CwdError::Unknown) => PathOrigin::unknown(),
        Ok(None) => pattern,
    }
}
