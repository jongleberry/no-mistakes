use super::{super::ArgumentValue, PathAnchor, PathOrigin};
use oxc_ast::ast::{Expression, TemplateLiteral};

impl PathOrigin {
    /// Only a proven suffix survives an opaque prefix or lossy projection.
    pub fn fixed_components(&self, glob: bool) -> impl Iterator<Item = &String> {
        let start = if glob && self.unsafe_node_glob_segments {
            self.segments.len()
        } else if self.dynamic || self.inexact_components || self.ambiguous_segments {
            self.segments.len().saturating_sub(self.known_join_suffix)
        } else {
            0
        };
        let cwd = self.glob_cwd_len.unwrap_or_default();
        self.segments
            .iter()
            .enumerate()
            .skip(start)
            .take_while(move |(index, part)| !glob || *index < cwd || !part.contains(['*', '?']))
            .map(|(_, part)| part)
    }

    /// A slash in the final literal separates it from the interpolation.
    pub(super) fn template_suffix(&mut self, template: &TemplateLiteral<'_>) {
        self.mark_inexact();
        let Some(last) = template.quasis.last() else {
            return;
        };
        let text = crate::ast::template_quasi_text(last);
        self.record_suffix(&text);
    }

    fn record_suffix(&mut self, text: &str) {
        if !self.dynamic && text.starts_with('/') {
            let suffix = Self::literal(text);
            if !suffix.ambiguous_segments && !suffix.dynamic {
                // Literal normalization already canceled paired parent steps.
                // Unpaired parents consume the prefix and prove no components.
                self.known_join_suffix = suffix
                    .segments
                    .iter()
                    .skip_while(|part| *part == "..")
                    .count();
            }
        }
    }

    /// Append `tail` as trailing components of `self`.
    pub(super) fn append(self, tail: Self) -> Self {
        self.append_using(tail, Self::append_single)
    }

    pub(super) fn join_append(self, tail: Self) -> Self {
        self.append_using(tail, |base, tail| base.append_joined(tail, true))
    }

    pub(super) fn glob_cwd_append(self, tail: Self) -> Self {
        self.append_using(tail, |base, tail| base.append_joined(tail, false))
    }

    fn append_joined(self, tail: Self, opaque_glob_syntax: bool) -> Self {
        let suffix = if tail.dynamic {
            tail.known_join_suffix
        } else if tail.inexact_components
            || tail.ambiguous_segments
            || !matches!(tail.anchor, PathAnchor::Relative | PathAnchor::Absolute)
        {
            0
        } else {
            // Literal parent steps can consume previously proven components.
            let parents = tail
                .segments
                .iter()
                .take_while(|part| *part == "..")
                .count();
            self.known_join_suffix.saturating_sub(parents) + tail.segments.len() - parents
        };
        let mut joined = self.append_single(tail);
        if joined.dynamic || joined.inexact_components || joined.ambiguous_segments {
            joined.known_join_suffix = suffix;
        }
        let opaque_prefix =
            joined.dynamic || (joined.anchor != PathAnchor::Module && joined.inexact_components);
        if opaque_glob_syntax && opaque_prefix {
            // A glob can walk the unknown prefix before it reaches the known suffix.
            joined.unsafe_glob_segments |= suffix != 0;
            joined.unsafe_node_glob_segments |= suffix != 0;
        }
        joined
    }

    fn append_using(self, tail: Self, append: fn(Self, Self) -> Self) -> Self {
        if self.alternatives.is_empty() && tail.alternatives.is_empty() {
            return append(self, tail);
        }
        Self::alternatives(
            self.atoms()
                .iter()
                .flat_map(|base| {
                    tail.atoms().iter().map(move |tail| {
                        if tail.anchor == PathAnchor::Unknown {
                            tail.clone()
                        } else {
                            append(base.clone(), tail.clone())
                        }
                    })
                })
                .collect(),
        )
    }
}

impl<'a> super::Projector<'a, '_> {
    fn template_anchor(&mut self, first: &Expression<'a>) -> bool {
        match first {
            Expression::Identifier(_) => true,
            Expression::StaticMemberExpression(member) => {
                matches!(member.object, Expression::ImportMeta(_))
                    && member.property.name == "dirname"
            }
            // A projected getter result may still be wrapped in a Promise.
            Expression::CallExpression(call) => {
                let callee = call.callee.get_inner_expression();
                let name = match callee {
                    Expression::Identifier(id) => id.name.as_str(),
                    Expression::StaticMemberExpression(member) => member.property.name.as_str(),
                    _ => return false,
                };
                matches!(name, "join" | "resolve")
                    && self.node_path_helper(callee, name, &call.arguments)
            }
            _ => false,
        }
    }

    pub(super) fn folded_template_path(
        &mut self,
        template: &TemplateLiteral<'a>,
        depth: usize,
    ) -> Option<PathOrigin> {
        // A stable module directory is an anchor. Fold the rest as one string
        // so substitutions cannot introduce artificial component boundaries.
        let first = template.expressions.first()?.get_inner_expression();
        let base = if template.quasis.first()?.value.raw.is_empty() && self.template_anchor(first) {
            Some(self.origin(first, depth + 1)).filter(|path| {
                path.anchor == PathAnchor::Module
                    && !path.dynamic
                    && !path.inexact_components
                    && path.alternatives.is_empty()
                    && path.root_tails.is_empty()
                    && path.value_kind == super::PathValueKind::Scalar
            })
        } else {
            None
        };
        let combined = self.template_text(template, depth, base.is_some())?;
        if let Some(base) = base {
            let tail = PathOrigin::literal(combined.strip_prefix('/')?);
            let mut path = base.append(tail);
            // The prefix is platform-dependent, but the path remains fully folded.
            if let Some((_, rest)) = combined.rsplit_once('\\') {
                if let Some(start) = rest.find('/') {
                    path.record_suffix(&rest[start..]);
                }
            }
            return Some(path);
        }
        Some(PathOrigin::literal(&combined))
    }

    pub(super) fn template_text(
        &mut self,
        template: &TemplateLiteral<'a>,
        depth: usize,
        skip_module: bool,
    ) -> Option<String> {
        let mut combined = String::new();
        for (index, quasi) in template
            .quasis
            .iter()
            .enumerate()
            .skip(usize::from(skip_module))
        {
            quasi.value.cooked?;
            combined.push_str(&crate::ast::template_quasi_text(quasi));
            if let Some(expression) = template.expressions.get(index) {
                let ArgumentValue::Scalar(serde_json::Value::String(value)) =
                    self.value(expression, depth + 1)
                else {
                    return None;
                };
                combined.push_str(&value);
            }
            if combined.len() > 4096 {
                return None;
            }
        }
        Some(combined)
    }
}
