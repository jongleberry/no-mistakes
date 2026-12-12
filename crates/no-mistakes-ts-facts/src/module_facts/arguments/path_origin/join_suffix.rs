use super::{super::ArgumentValue, PathAnchor, PathOrigin};
use oxc_ast::ast::{Expression, TemplateLiteral};

impl PathOrigin {
    /// Only a proven suffix survives an opaque prefix or lossy projection.
    pub fn fixed_components(&self) -> &[String] {
        if self.dynamic || self.inexact_components || self.ambiguous_segments {
            &self.segments[self.segments.len().saturating_sub(self.known_join_suffix)..]
        } else {
            &self.segments
        }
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
        self.append_using(tail, Self::append_joined)
    }

    fn append_joined(self, tail: Self) -> Self {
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
        if joined.dynamic {
            joined.known_join_suffix = suffix;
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
    pub(super) fn folded_template_path(
        &mut self,
        template: &TemplateLiteral<'a>,
        depth: usize,
    ) -> Option<PathOrigin> {
        // A stable module directory is an anchor. Fold the rest as one string
        // so substitutions cannot introduce artificial component boundaries.
        let module = matches!(template.expressions.first().map(Expression::get_inner_expression),
            Some(Expression::StaticMemberExpression(member))
                if matches!(member.object, Expression::ImportMeta(_))
                    && member.property.name == "dirname")
            && template.quasis.first()?.value.raw.is_empty()
            && self.module_meta_paths_stable();
        let combined = self.template_text(template, depth, module)?;
        if module {
            let tail = PathOrigin::literal(combined.strip_prefix('/')?);
            let mut path = PathOrigin::anchored(PathAnchor::Module).append(tail);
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

    pub(super) fn required_path_join(
        &mut self,
        id: &oxc_ast::ast::IdentifierReference<'a>,
        symbol: oxc_semantic::SymbolId,
    ) -> bool {
        self.const_init(id)
            .and_then(|init| self.global_require_source(init))
            .is_some_and(|module| matches!(module.as_str(), "path" | "node:path"))
            && self.path_object_calls_only(symbol)
    }
}
