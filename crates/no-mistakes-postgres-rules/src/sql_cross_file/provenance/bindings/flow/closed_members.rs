//! A member whose declared type closes what it can hold: a number or a finite
//! set of strings.
use super::super::Bindings;
use no_mistakes_ts_facts::extract::{ValueParameter, ValueProjection, ValueType};
use no_mistakes_ts_facts::fx::FxHashSet;
use std::path::{Path, PathBuf};

/// A type alias already followed with this many members left to read.
type Visited = FxHashSet<(PathBuf, String, usize)>;

/// `type A = A['x']` adds a member at each step and never ends. No real type
/// reads this many members in a row.
const MOST_MEMBERS: usize = 32;

impl Bindings<'_> {
    /// Whether the member at `members` of a parameter is closed by its type.
    pub fn closed_member(&self, file: &Path, scope: usize, name: &str, members: &[String]) -> bool {
        if members.is_empty() {
            return false;
        }
        let path: Vec<_> = members.iter().map(String::as_str).collect();
        self.closed_parameter_member(file, scope, name, &path)
    }

    /// Whether the member at `members` of a parameter is such a member.
    pub(super) fn closed_parameter_member(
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
        let flow = self.facts.get_ts_facts(file)?.value_flow;
        let names = flow.identifiers.pattern_types.get(&parameter.scope)?;
        names.get(parameter.name.as_str())
    }

    /// Whether the member at `path` of `shape` is a number or a finite set of
    /// strings, or one of these joined with `null` or `undefined`. A member that
    /// neither the type nor an interface it extends declares is not.
    fn closed_shape(
        &self,
        file: &Path,
        shape: &ValueType,
        path: &[&str],
        visited: &mut Visited,
    ) -> bool {
        match shape {
            ValueType::Number => path.is_empty(),
            ValueType::FiniteStringLiterals
            | ValueType::Element(_)
            | ValueType::Keyof(_)
            | ValueType::ObjectValues(_) => path.is_empty() && self.finite_string_type(file, shape),
            ValueType::Object(members) => path.split_first().is_some_and(|(key, rest)| {
                members
                    .get(*key)
                    .is_some_and(|member| self.closed_shape(file, member, rest, visited))
            }),
            // `null` and `undefined` add one fixed text each, and a fallback
            // replaces them.
            ValueType::Nullable(inner) | ValueType::Wrapper(inner) => {
                self.closed_shape(file, inner, path, visited)
            }
            ValueType::Pick(inner, keys) => {
                path.first()
                    .is_some_and(|key| keys.iter().any(|k| k == key))
                    && self.closed_shape(file, inner, path, visited)
            }
            ValueType::Member(..) if path.len() >= MOST_MEMBERS => false,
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

    /// A type alias, interface, or string enum of this module, or an imported one.
    fn closed_named_type(
        &self,
        file: &Path,
        name: &str,
        path: &[&str],
        visited: &mut Visited,
    ) -> bool {
        if let Some(ts) = self.facts.get_ts_facts(file) {
            let flow = ts.value_flow;
            if let Some(shape) = flow.type_shapes.get(name) {
                return self.closed_shape(file, shape, path, visited);
            }
            if let Some(shape) = flow.identifiers.interfaces.get(name) {
                if let ValueType::Object(members) = shape {
                    if let Some((key, rest)) = path.split_first() {
                        if let Some(member) = members.get(*key) {
                            return self.closed_shape(file, member, rest, visited);
                        }
                    }
                    if let Some(bases) = flow.identifiers.interface_extends.get(name) {
                        return bases.iter().any(|base| {
                            self.closed_shape(
                                file,
                                &ValueType::Reference(base.clone()),
                                path,
                                visited,
                            )
                        });
                    }
                    return false;
                }
                return self.closed_shape(file, shape, path, visited);
            }
        }
        self.graph
            .and_then(|graph| graph.imported_type(file, name))
            .is_some_and(|(producer, exported)| {
                self.closed_shape(&producer, &ValueType::Reference(exported), path, visited)
            })
    }
}
