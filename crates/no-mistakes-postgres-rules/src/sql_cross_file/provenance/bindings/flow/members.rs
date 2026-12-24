use super::super::Bindings;
use super::Seen;
use no_mistakes_ts_facts::extract::ValueExpression;
use std::path::Path;

impl Bindings<'_> {
    pub(super) fn member_unbounded(
        &self,
        file: &Path,
        inner: &ValueExpression,
        key: &str,
        seen: &mut Seen,
    ) -> bool {
        match inner {
            ValueExpression::Object(fields, _) => fields
                .get(key)
                .is_some_and(|field| self.expr_unbounded(file, field, seen)),
            ValueExpression::Awaited(next) => self.member_unbounded(file, next, key, seen),
            // A member of an unbounded member, as in `req.query.sort`.
            ValueExpression::Member(base, inner_key) => {
                self.member_unbounded(file, base, inner_key, seen)
            }
            ValueExpression::Named {
                name,
                scope,
                offset,
                ..
            } => {
                let Some(binding) = self.value(file, scope.unwrap_or(0), name, *offset) else {
                    return self.unbound_root(file, name, *scope, *offset, seen);
                };
                let id = (binding.scope, binding.name.clone(), binding.declared_at);
                if !seen.bindings.insert(id.clone()) {
                    return false;
                }
                let found = self.member_unbounded(file, &binding.value, key, seen);
                seen.bindings.remove(&id);
                found
            }
            ValueExpression::Call(start, end) => {
                self.returned_field_unbounded(file, *start, *end, key, seen)
            }
            ValueExpression::Either(left, right)
            | ValueExpression::ShortCircuit(_, left, right)
            | ValueExpression::Nullish(left, right)
            | ValueExpression::Default(left, right) => {
                self.member_unbounded(file, left, key, seen)
                    || self.member_unbounded(file, right, key, seen)
            }
            _ => false,
        }
    }

    /// The object of a member read that no local binds, judged as `${root.key}`
    /// written into the SQL is: usually an open parameter.
    fn unbound_root(
        &self,
        file: &Path,
        name: &str,
        scope: Option<usize>,
        at: u32,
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
                .assignment_unbounded(file, 0, name, at, seen)
                .unwrap_or(false);
        }
        // A callback over the elements of a collection gets what the collection
        // holds, so its parameter is as open as that receiver.
        if let Some((receiver, initial)) = self.callback_receiver(file, scope, name) {
            return self.expr_unbounded(file, receiver, seen)
                || initial.is_some_and(|initial| self.expr_unbounded(file, initial, seen));
        }
        self.named_unbounded(file, name, scope, at, seen)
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
        let callback = ValueExpression::Callable(parameter.owner);
        let calls = &self.facts.get_ts_facts(file)?.value_flow.calls;
        calls.iter().find_map(|call| {
            let ValueExpression::Member(receiver, method) = &call.callee else {
                return None;
            };
            if !ELEMENT_METHODS.contains(&method.as_str()) || !call.arguments.contains(&callback) {
                return None;
            }
            let accumulator =
                parameter.index == 0 && matches!(method.as_str(), "reduce" | "reduceRight");
            let initial = call.arguments.get(1).filter(|_| accumulator);
            Some((receiver.as_ref(), initial))
        })
    }
}

/// Methods that call a function with what the receiver holds.
const ELEMENT_METHODS: &[&str] = &[
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flatMap",
    "forEach",
    "map",
    "reduce",
    "reduceRight",
    "some",
    "sort",
    "then",
    "toSorted",
];
