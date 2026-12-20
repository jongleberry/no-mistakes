use super::{Environment, Evaluator, Value};
use crate::fx::FxHashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(in crate::query_annotation) enum TransientRoot {
    Argument(u64),
    Builder(u64),
    Environment(Environment),
}

impl<F: Fn(&str, &Path) -> Option<PathBuf>> Evaluator<'_, F> {
    pub(super) fn with_temporary_roots<T>(&mut self, evaluate: impl FnOnce(&mut Self) -> T) -> T {
        let previous = self.transient_roots.len();
        let value = evaluate(self);
        self.transient_roots.truncate(previous);
        value
    }

    pub(super) fn retain_temporary_roots(&mut self, value: &Value) {
        retain(value, &mut self.transient_roots);
    }

    pub(super) fn retain_temporary_values(&mut self, values: &[Value]) {
        for value in values {
            retain(value, &mut self.transient_roots);
        }
    }

    pub(super) fn call(
        &mut self,
        callee: &super::Expr,
        args: &[super::Expr],
        span: (u32, u32),
        path: &Path,
        env: &Environment,
        context: (u8, bool),
    ) -> Value {
        self.with_temporary_roots(|this| {
            this.call_with_roots(callee, args, span, path, env, context)
        })
    }

    pub(super) fn container(
        &mut self,
        expr: &super::Expr,
        children: &[super::Expr],
        path: &Path,
        env: &Environment,
        context: (u8, bool),
    ) -> Value {
        self.with_temporary_roots(|this| {
            this.container_with_roots(expr, children, path, env, context)
        })
    }

    pub(super) fn opaque_callbacks(&mut self, arguments: &[Value], depth: u8) {
        self.with_temporary_roots(|this| {
            this.retain_temporary_values(arguments);
            this.opaque_callbacks_with_roots(arguments, depth);
        });
    }
}

pub(super) fn retain(value: &Value, roots: &mut Vec<TransientRoot>) {
    match value {
        Value::Array(id) | Value::Arguments(id) => {
            roots.push(TransientRoot::Argument(*id));
        }
        Value::Prefix(_, _, Some(id)) => {
            roots.push(TransientRoot::Builder(*id));
        }
        Value::Function(_, _, env) => {
            roots.push(TransientRoot::Environment(*env));
        }
        Value::Promise(value) | Value::Evaluated(value, _) => retain(value, roots),
        Value::Aggregate(values)
        | Value::References(values)
        | Value::Object(values)
        | Value::Record(values, _)
        | Value::Joined(values)
        | Value::Possible(values)
            if values.contains_reference() || values.contains_environment() =>
        {
            roots.extend_from_slice(values.projection(|| {
                let mut projected = Vec::new();
                for child in values {
                    retain(child, &mut projected);
                }
                // Keep first-visit order and collapse shared DAG paths at each level.
                if projected.len() == 2 && projected[0] == projected[1] {
                    projected.pop();
                } else if projected.len() > 2 {
                    let mut seen = FxHashSet::default();
                    projected.retain(|root| seen.insert(*root));
                }
                projected.into_boxed_slice()
            }));
        }
        _ => {}
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
