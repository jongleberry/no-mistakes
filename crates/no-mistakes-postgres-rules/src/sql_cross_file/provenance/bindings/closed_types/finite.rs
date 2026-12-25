use super::{Bindings, Path, ValueExpression, ValueType};

mod tuples;

impl Bindings<'_> {
    pub fn finite_string_parameter(&self, file: &Path, scope: usize, name: &str) -> bool {
        self.numeric_parameter_bounds_only
            && self
                .scoped_parameters(file, scope, name)
                .iter()
                .any(|parameter| {
                    parameter
                        .type_reference
                        .as_ref()
                        .is_some_and(|shape| self.finite_string_type(file, shape))
                        && self.closed_parameter_default(
                            file,
                            parameter,
                            &mut super::defaults::Seen::default(),
                        )
                })
    }

    pub(in super::super) fn parameter_at(
        &self,
        file: &Path,
        scope: usize,
        name: &str,
        at: u32,
    ) -> bool {
        self.parameter(file, scope, name)
            || self.widened_finite_string_flow(
                file,
                scope,
                name,
                at,
                &mut super::super::flow::Seen::default(),
            )
    }

    pub(in crate::sql_cross_file::provenance::bindings) fn finite_string_type(
        &self,
        file: &Path,
        shape: &ValueType,
    ) -> bool {
        self.finite_string_type_inner(file, shape, &mut Default::default())
    }

    fn finite_string_type_inner(
        &self,
        file: &Path,
        shape: &ValueType,
        visited: &mut no_mistakes_ts_facts::fx::FxHashSet<(std::path::PathBuf, String)>,
    ) -> bool {
        match shape {
            ValueType::FiniteStringLiterals => true,
            ValueType::Nullable(inner) | ValueType::Wrapper(inner) => {
                self.finite_string_type_inner(file, inner, visited)
            }
            ValueType::Element(name) => self.check_named(file, name, Self::finite_tuple),
            ValueType::Keyof(name) => self.check_named(file, name, Self::finite_key_object),
            ValueType::ObjectValues(name) => {
                self.check_named(file, name, Self::finite_string_object)
            }
            ValueType::Reference(name) => {
                let key = (file.to_path_buf(), name.clone());
                if !visited.insert(key.clone()) {
                    return false;
                }
                let local = self.facts.get_ts_facts(file).and_then(|ts| {
                    let flow = ts.value_flow;
                    flow.type_shapes
                        .get(name)
                        .or_else(|| flow.identifiers.interfaces.get(name))
                });
                let resolved = if let Some(shape) = local {
                    self.finite_string_type_inner(file, shape, visited)
                } else {
                    self.graph
                        .and_then(|graph| graph.imported_type(file, name))
                        .is_some_and(|(producer, local)| {
                            self.finite_string_type_inner(
                                &producer,
                                &ValueType::Reference(local),
                                visited,
                            )
                        })
                };
                visited.remove(&key);
                resolved
            }
            _ => false,
        }
    }

    fn check_named(
        &self,
        file: &Path,
        name: &str,
        predicate: fn(&Self, &Path, &str) -> bool,
    ) -> bool {
        predicate(self, file, name)
            || self
                .graph
                .and_then(|g| g.imported_type(file, name))
                .is_some_and(|(producer, local)| predicate(self, &producer, &local))
    }

    pub(in super::super) fn widened_finite_string_flow(
        &self,
        file: &Path,
        scope: usize,
        name: &str,
        at: u32,
        seen: &mut super::super::flow::Seen,
    ) -> bool {
        if !self.widened_string_assertion_at(file, at) {
            return false;
        }
        self.finite_string_source(file, scope, name, at, seen)
    }

    fn widened_string_assertion_at(&self, file: &Path, at: u32) -> bool {
        self.facts
            .get_ts_facts(file)
            .and_then(|ts| ts.value_flow.widened_string_assertions.get(&at))
            .is_some_and(|shapes| {
                shapes
                    .iter()
                    .any(|shape| !self.finite_string_type(file, shape))
            })
    }

    fn finite_string_source(
        &self,
        file: &Path,
        scope: usize,
        name: &str,
        at: u32,
        seen: &mut super::super::flow::Seen,
    ) -> bool {
        if self.finite_string_parameter(file, scope, name) {
            return true;
        }
        let Some(binding) = self.value(file, scope, name, at) else {
            return false;
        };
        if !binding.immutable {
            return false;
        }
        let key = (binding.scope, binding.name.clone(), binding.declared_at);
        if !seen.bindings.insert(key.clone()) {
            return false;
        }
        let result = match &binding.value {
            ValueExpression::Named {
                name,
                scope,
                offset,
                ..
            } => self.finite_string_source(file, scope.unwrap_or(0), name, *offset, seen),
            ValueExpression::Derived(parts) => parts
                .iter()
                .any(|part| self.finite_string_expression_source(file, part, seen)),
            ValueExpression::Awaited(inner) => {
                self.finite_string_expression_source(file, inner, seen)
            }
            _ => false,
        };
        seen.bindings.remove(&key);
        result
    }

    fn finite_string_expression_source(
        &self,
        file: &Path,
        expression: &ValueExpression,
        seen: &mut super::super::flow::Seen,
    ) -> bool {
        match expression {
            ValueExpression::Named {
                name,
                scope,
                offset,
                ..
            } => self.finite_string_source(file, scope.unwrap_or(0), name, *offset, seen),
            ValueExpression::Derived(parts) => parts
                .iter()
                .any(|part| self.finite_string_expression_source(file, part, seen)),
            ValueExpression::Awaited(inner) => {
                self.finite_string_expression_source(file, inner, seen)
            }
            _ => false,
        }
    }
}
