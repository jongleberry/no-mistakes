use super::{Evaluator, Value};
use crate::query_annotation::Expr;
use no_mistakes_ts_facts::extract::ImportedBindingKind;
use std::path::{Path, PathBuf};

// Only lowering creates this root. An ordinary member read on a saved
// object still has to account for an unknown getter.
fn destructured_result(mut object: &Expr) -> bool {
    while let Expr::Member(parent, _) = object {
        object = parent;
    }
    matches!(object, Expr::Name(local) if local == crate::query_annotation::statements::destructured::RESULT)
}

impl<F: Fn(&str, &Path) -> Option<PathBuf>> Evaluator<'_, F> {
    pub(super) fn member_expr(
        &mut self,
        object: &Expr,
        name: &str,
        path: &Path,
        env: &super::Environment,
        context: (u8, bool),
    ) -> Value {
        let (depth, generic) = context;
        if let Some(value) = self.namespace_member(object, name, path, *env, depth, generic) {
            value
        } else {
            let receiver = self.expr(object, path, env, depth, generic);
            // A completed helper call followed by an own data read has no
            // additional getter effect. Keep that proof for the next operand.
            let projection = destructured_result(object);
            let evaluated = projection || matches!(receiver, Value::Evaluated(_, true));
            let receiver = receiver.exposed();
            let own = evaluated
                && self.files[path].facts.precise_records
                && matches!(&receiver, Value::Record(_, keys) if keys.iter().any(|key| key == name));
            if projection && !own {
                let value = self.destructured_length(receiver, name, path);
                return Value::Evaluated(Box::new(value), true);
            }
            let value = self.member(receiver, name, path);
            if own
                && !matches!(&value, Value::Prefix(_, _, Some(id)) if self.invalidated_builders.contains(id))
            {
                Value::Evaluated(Box::new(value), true)
            } else {
                value
            }
        }
    }

    // The call already applied its effects. Keep unsupported reads inert,
    // including holes from deletion, which ordinary length reads can ignore.
    fn destructured_length(&self, receiver: Value, name: &str, path: &Path) -> Value {
        let Value::Array(id) = receiver else {
            return Value::Unknown;
        };
        if name != "length"
            || self
                .deleted_argument_slots
                .iter()
                .any(|(array, _)| *array == id)
        {
            return Value::Unknown;
        }
        match self.member(receiver, name, path) {
            number @ Value::Number(_) => number,
            _ => Value::Unknown,
        }
    }

    pub(super) fn static_namespace_read(
        &self,
        object: &Expr,
        path: &Path,
        env: super::Environment,
    ) -> bool {
        if let Expr::Sequence(parts) = object {
            return parts
                .last()
                .is_some_and(|part| self.static_namespace_read(part, path, env));
        }
        let Expr::Name(local) = object else {
            return false;
        };
        let file = &self.files[path];
        !self.scopes[env].contains_key(local)
            && self.mapped_parameter_value(env, local).is_none()
            && file.module.imports.get(local).is_some_and(|index| {
                file.module.ts.imported_bindings()[*index].kind == ImportedBindingKind::Namespace
            })
    }

    pub(super) fn namespace_member(
        &mut self,
        object: &Expr,
        name: &str,
        path: &Path,
        env: super::Environment,
        depth: u8,
        generic: bool,
    ) -> Option<Value> {
        let Expr::Name(local) = object else {
            return None;
        };
        if self.scopes[env].contains_key(local) || self.mapped_parameter_value(env, local).is_some()
        {
            return None;
        }
        let file = &self.files[path];
        let import = file
            .module
            .imports
            .get(local)
            .map(|index| &file.module.ts.imported_bindings()[*index])?;
        if import.kind != ImportedBindingKind::Namespace {
            return None;
        }
        let target = file.module.target(&import.specifier, path, &self.resolve)?;
        Some(
            self.lookup_export(target, name, depth, generic)
                .unwrap_or(Value::Unknown),
        )
    }

    pub(super) fn member(&self, object: Value, name: &str, path: &Path) -> Value {
        match object {
            // The intrinsic length is a primitive; passing it cannot expose
            // an argument slot or a callback captured by the container.
            Value::Array(id)
                if name == "length"
                    && self.files[path].facts.precise_records
                    && (self.invalidated_builders.contains(&id)
                        || self
                            .argument_extra_slots
                            .get(&id)
                            .is_some_and(|slots| !slots.is_empty())) =>
            {
                Value::Failure("sparse-or-opaque-collection-shape")
            }
            Value::Arguments(id) | Value::Array(id) if name == "length" => {
                if self.conditional_collection_shape(id) {
                    Value::Failure("conditional-collection-shape")
                } else if self.invalidated_builders.contains(&id) {
                    Value::Unknown
                } else {
                    if self.files[path].facts.precise_records {
                        Value::Number(self.argument_objects[&id].len() as i64)
                    } else {
                        Value::Primitive
                    }
                }
            }
            Value::Record(values, keys)
                if self.files[path].facts.precise_records && !name.is_empty() =>
            {
                keys.iter()
                    .rposition(|key| key == name)
                    .and_then(|index| values.get(index).cloned())
                    .unwrap_or(Value::Unknown)
            }
            Value::Failure(reason) => Value::Failure(reason),
            Value::Unknown if self.files[path].facts.precise_records => {
                Value::Failure("opaque-member-or-getter")
            }
            // Preserve conservative member effects for other object shapes.
            value => member_candidates(value),
        }
    }
}

pub(super) fn member_candidates(value: Value) -> Value {
    match value.exposed() {
        Value::Record(values, _) => Value::Aggregate(values),
        Value::Object(values) => Value::Aggregate(values),
        Value::Aggregate(values) | Value::Joined(values) | Value::Possible(values) => {
            Value::Aggregate(
                values
                    .into_iter()
                    .map(member_candidates)
                    .collect::<Vec<_>>()
                    .into(),
            )
        }
        value => Value::Aggregate(vec![value].into()),
    }
}
