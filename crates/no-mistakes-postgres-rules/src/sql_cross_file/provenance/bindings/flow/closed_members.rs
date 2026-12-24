//! A member whose declared type closes what it can hold: a number or a finite
//! set of strings. It stays closed when a local copies it.
use super::super::Bindings;
use no_mistakes_ts_facts::extract::{ValueExpression, ValueParameter, ValueProjection, ValueType};
use no_mistakes_ts_facts::fx::FxHashSet;
use std::path::{Path, PathBuf};

/// A type alias already followed with this many members left to read.
type Visited = FxHashSet<(PathBuf, String, usize)>;

impl Bindings<'_> {
    /// Whether `value` reads such a member of a parameter, also through locals
    /// that hold the parameter or one of its members.
    pub(super) fn closed_member(&self, file: &Path, value: &ValueExpression) -> bool {
        if !self.numeric_parameter_bounds_only {
            return false;
        }
        let mut members = Vec::new();
        let mut value = value;
        let mut seen = FxHashSet::default();
        loop {
            match value {
                ValueExpression::Member(base, key) => {
                    members.push(key.as_str());
                    value = base;
                }
                ValueExpression::Named {
                    name,
                    scope: Some(scope),
                    offset,
                    ..
                } => match self.value(file, *scope, name, *offset) {
                    Some(binding)
                        if self.keeps_value(file, binding) && seen.insert(binding.declared_at) =>
                    {
                        value = &binding.value;
                    }
                    Some(_) => return false,
                    None => {
                        members.reverse();
                        return !members.is_empty()
                            && self.closed_parameter_member(file, *scope, name, &members);
                    }
                },
                _ => return false,
            }
        }
    }

    fn closed_parameter_member(
        &self,
        file: &Path,
        scope: usize,
        name: &str,
        members: &[&str],
    ) -> bool {
        let parameters = self.scoped_parameters(file, scope, name);
        !parameters.is_empty()
            && self.plain_parameter(file, scope, name)
            && !self.member_written(file, scope, name)
            && parameters
                .iter()
                .all(|parameter| self.closed_declaration(file, parameter, members))
    }

    fn closed_declaration(
        &self,
        file: &Path,
        parameter: &ValueParameter,
        members: &[&str],
    ) -> bool {
        if parameter.invalidated_at.is_some() || !parameter.mutation_contexts.is_empty() {
            return false;
        }
        // A destructured name is itself a member of the annotated parameter.
        let mut path = Vec::new();
        for projection in &parameter.projection {
            let ValueProjection::Member(key) = projection else {
                return false;
            };
            path.push(key.as_str());
        }
        path.extend_from_slice(members);
        parameter
            .type_reference
            .as_ref()
            .or_else(|| self.pattern_type(file, parameter))
            .is_some_and(|shape| self.closed_shape(file, shape, &path, &mut FxHashSet::default()))
    }

    fn pattern_type(&self, file: &Path, parameter: &ValueParameter) -> Option<&ValueType> {
        let binding = (parameter.scope, parameter.name.clone());
        let flow = self.facts.get_ts_facts(file)?.value_flow;
        flow.identifiers.pattern_types.get(&binding)
    }

    fn member_written(&self, file: &Path, scope: usize, name: &str) -> bool {
        self.facts.get_ts_facts(file).is_some_and(|ts| {
            ts.value_flow.identifier_writes.iter().any(|write| {
                write.scope == scope && write.name == name && !write.members.is_empty()
            })
        })
    }

    /// Whether the member at `path` of `shape` is a number or a finite set of
    /// strings, or one of these joined with `null` or `undefined`. A member that
    /// the type does not declare itself is not.
    fn closed_shape(
        &self,
        file: &Path,
        shape: &ValueType,
        path: &[&str],
        visited: &mut Visited,
    ) -> bool {
        match shape {
            ValueType::Number => path.is_empty(),
            ValueType::FiniteStringLiterals | ValueType::Element(_) => {
                path.is_empty() && self.finite_string_type(file, shape)
            }
            ValueType::Object(members) => path.split_first().is_some_and(|(key, rest)| {
                members
                    .get(*key)
                    .is_some_and(|member| self.closed_shape(file, member, rest, visited))
            }),
            // `null` and `undefined` add one fixed text each, and a fallback
            // replaces them.
            ValueType::Nullable(inner) => self.closed_shape(file, inner, path, visited),
            ValueType::Member(object, key) => {
                let mut deeper = vec![key.as_str()];
                deeper.extend_from_slice(path);
                self.closed_shape(file, object, &deeper, visited)
            }
            ValueType::Reference(name) => {
                visited.insert((file.to_path_buf(), name.clone(), path.len()))
                    && self.closed_named_type(file, name, path, visited)
            }
            _ => false,
        }
    }

    /// A type alias or interface of this module, or an imported one.
    fn closed_named_type(
        &self,
        file: &Path,
        name: &str,
        path: &[&str],
        visited: &mut Visited,
    ) -> bool {
        let local = self.facts.get_ts_facts(file).and_then(|ts| {
            let flow = ts.value_flow;
            flow.type_shapes
                .get(name)
                .or_else(|| flow.identifiers.interfaces.get(name))
        });
        if let Some(shape) = local {
            return self.closed_shape(file, shape, path, visited);
        }
        self.graph
            .and_then(|graph| graph.imported_type(file, name))
            .is_some_and(|(producer, exported)| {
                self.closed_shape(&producer, &ValueType::Reference(exported), path, visited)
            })
    }
}
