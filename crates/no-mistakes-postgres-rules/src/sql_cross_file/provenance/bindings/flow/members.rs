//! Whether a member read flows from an unbounded source. The whole path travels
//! through every value the object can be, so the parameter it starts from is
//! judged by the member that is read, whatever copied the object.
use super::super::Bindings;
use super::Seen;
use no_mistakes_ts_facts::extract::ValueExpression;
use std::path::Path;

impl Bindings<'_> {
    /// `value` itself, or its member at `path`.
    pub(in super::super) fn read_unbounded(
        &self,
        file: &Path,
        value: &ValueExpression,
        path: &[&str],
        seen: &mut Seen,
    ) -> bool {
        if path.is_empty() {
            self.expr_unbounded(file, value, seen)
        } else {
            self.member_unbounded(file, value, path, seen)
        }
    }

    // A written property carries the later spreads that can override it. A key
    // with no write can come from any spread.
    pub(super) fn literal_object_field_unbounded(
        &self,
        file: &Path,
        fields: &no_mistakes_ts_facts::fx::FxHashMap<String, ValueExpression>,
        spreads: &[ValueExpression],
        path: &[&str],
        seen: &mut Seen,
    ) -> bool {
        path.split_first().is_some_and(|(key, rest)| {
            if let Some(field) = fields.get(*key) {
                return self.read_unbounded(file, field, rest, seen);
            }
            spreads
                .iter()
                .any(|spread| self.member_unbounded(file, spread, path, seen))
        })
    }

    pub(super) fn member_unbounded(
        &self,
        file: &Path,
        inner: &ValueExpression,
        path: &[&str],
        seen: &mut Seen,
    ) -> bool {
        match inner {
            ValueExpression::Object(fields, _) => {
                self.literal_object_field_unbounded(file, fields, &[], path, seen)
            }
            ValueExpression::OpenObject(fields, spreads, _) => {
                self.literal_object_field_unbounded(file, fields, spreads, path, seen)
            }
            ValueExpression::Awaited(next) => self.member_unbounded(file, next, path, seen),
            ValueExpression::Member(base, key) => {
                let mut deeper = vec![key.as_str()];
                deeper.extend_from_slice(path);
                self.member_unbounded(file, base, &deeper, seen)
            }
            ValueExpression::Named {
                name,
                scope,
                offset,
                ..
            } => {
                let Some(binding) = self.value(file, scope.unwrap_or(0), name, *offset) else {
                    return self.unbound_root(file, name, *scope, *offset, path, seen);
                };
                let id = (binding.scope, binding.name.clone(), binding.declared_at);
                if !seen.bindings.insert(id.clone()) {
                    return false;
                }
                let found = self.member_unbounded(file, &binding.value, path, seen);
                seen.bindings.remove(&id);
                found
            }
            ValueExpression::Call(start, end) => {
                self.returned_field_unbounded(file, *start, *end, path, seen)
            }
            ValueExpression::Either(left, right)
            | ValueExpression::ShortCircuit(_, left, right)
            | ValueExpression::Nullish(left, right)
            | ValueExpression::Default(left, right) => {
                self.member_unbounded(file, left, path, seen)
                    || self.member_unbounded(file, right, path, seen)
            }
            // The arms of a ternary.
            ValueExpression::Derived(parts) => parts
                .iter()
                .any(|part| self.member_unbounded(file, part, path, seen)),
            _ => false,
        }
    }

    /// The object of a member read that no local binds, judged as `${root.key}`
    /// written into the SQL is: usually an open parameter.
    pub(super) fn unbound_root(
        &self,
        file: &Path,
        name: &str,
        scope: Option<usize>,
        at: u32,
        path: &[&str],
        seen: &mut Seen,
    ) -> bool {
        // Every parameter, catch binding and loop variable resolves to a scope,
        // so a name without one is an import or a global. Looking it up in
        // scope 0 would match any parameter of that name in the file.
        let Some(scope) = scope else {
            return false;
        };
        // A module-level name is not another function's parameter.
        if scope == 0 {
            return self
                .assignment_unbounded(file, 0, name, at, path, seen)
                .unwrap_or(false);
        }
        if self.numeric_parameter_bounds_only
            && self.closed_parameter_member(file, scope, name, path)
        {
            return false;
        }
        // A callback over the elements of a collection gets what the collection
        // holds, so its parameter is as open as that receiver.
        if let Some((receiver, initial)) = self.callback_receiver(file, scope, name) {
            return self.expr_unbounded(file, receiver, seen)
                || initial.is_some_and(|initial| self.expr_unbounded(file, initial, seen));
        }
        self.assignment_unbounded(file, scope, name, at, path, seen)
            .unwrap_or_else(|| self.parameter_at(file, scope, name, at))
    }

    /// The object whose method takes the function that declares the parameter,
    /// and the initial value when that parameter is a `reduce` accumulator.
    fn callback_receiver(
        &self,
        file: &Path,
        scope: usize,
        name: &str,
    ) -> Option<(&ValueExpression, Option<&ValueExpression>)> {
        let parameter = self.scoped_parameters(file, scope, name).first().copied()?;
        let call = self.element_call(file, parameter.owner)?;
        let ValueExpression::Member(receiver, method) = &call.callee else {
            return None;
        };
        let accumulator =
            parameter.index == 0 && matches!(method.as_str(), "reduce" | "reduceRight");
        let initial = call.arguments.get(1).filter(|_| accumulator);
        Some((receiver.as_ref(), initial))
    }
}
