use super::bindings::{resolve_expr, Binding, Scope};
use super::calls::CallFinder;
use super::scope::CeleryUncertain;
use ruff_python_ast::{CmpOp, Expr, ExprCall, ExprCompare};
use ruff_text_size::Ranged;

#[derive(Clone, Copy)]
pub(super) enum Consumption {
    Full,
    Partial,
    Unknown,
}

impl CallFinder<'_, '_, '_> {
    pub(super) fn compare(&mut self, expr: &ExprCompare) {
        for (op, rhs) in expr.ops.iter().zip(expr.comparators()) {
            if matches!(op, CmpOp::In | CmpOp::NotIn) {
                self.consume(rhs, Consumption::Partial);
            }
        }
    }

    pub(super) fn consumers(&mut self, call: &ExprCall) {
        if let Expr::Attribute(attr) = call.func.as_ref() {
            if attr.attr.as_str() == "__next__" {
                self.consume(&attr.value, Consumption::Partial);
                return;
            }
        }
        let Some(mode) = consumption(call, self.scope) else {
            return;
        };
        for (idx, arg) in call.arguments.args.iter().enumerate() {
            self.consume(arg, if idx == 0 { mode } else { Consumption::Unknown });
        }
        for kw in &call.arguments.keywords {
            self.consume(&kw.value, Consumption::Unknown);
        }
    }
}

fn consumption(call: &ExprCall, scope: &Scope) -> Option<Consumption> {
    Some(match call.func.as_ref() {
        Expr::Name(name) if !scope.contains_key(name.id.as_str()) => match name.id.as_str() {
            "iter" | "enumerate" | "map" | "filter" | "zip" | "repr" | "print" => return None,
            "any" | "all" | "next" => Consumption::Partial,
            "list" | "tuple" | "dict" | "set" | "frozenset" | "sum" | "sorted" | "min" | "max"
            | "bytes" | "bytearray" => Consumption::Full,
            _ => Consumption::Unknown,
        },
        Expr::Attribute(attr)
            if attr.attr.as_str() == "join"
                && matches!(
                    attr.value.as_ref(),
                    Expr::StringLiteral(_) | Expr::BytesLiteral(_)
                ) =>
        {
            Consumption::Full
        }
        _ => Consumption::Unknown,
    })
}

// Every alias of a generator shares its cursor. Move a definitely drained
// generator out of the deferred set. Branch joins and partial reads retain
// possible publishes through the analysis policy.
pub(super) fn after_call(expr: &Expr, scope: &mut Scope, conditional: bool) {
    let Expr::Call(call) = expr else {
        return;
    };
    let Some(mode) = consumption(call, scope) else {
        return;
    };
    if let Expr::Attribute(attr) = call.func.as_ref() {
        if attr.attr.as_str() == "__next__" {
            advance(&attr.value, scope, false);
            return;
        }
    }
    for (idx, arg) in call.arguments.args.iter().enumerate() {
        let exhausted = !conditional && idx == 0 && matches!(mode, Consumption::Full);
        advance(arg, scope, exhausted);
    }
    for kw in &call.arguments.keywords {
        advance(&kw.value, scope, false);
    }
}

pub(super) fn advance(expr: &Expr, scope: &mut Scope, exhausted: bool) {
    use no_mistakes_dynamodb_engine::python::scope_flow::ScopeBinding;
    let Expr::Name(name) = expr else {
        return;
    };
    let Some(Binding::Deferred(body)) = scope.get(name.id.as_str()).cloned() else {
        return;
    };
    for value in scope.values_mut() {
        if matches!(value, Binding::Deferred(other) if *other == body) {
            *value = if exhausted {
                Binding::Local
            } else {
                value.clone().combine_uncertain(Binding::Local)
            };
        }
    }
}

// Adapters are lazy. Multi-input map and zip can stop when any input runs
// out, so preserve every deferred body but do not assume it runs to completion.
pub(super) fn wrapped(name: &str, call: &ExprCall, scope: &Scope) -> Option<Binding> {
    let args = &call.arguments.args;
    let inputs = match name {
        "iter" | "enumerate" => args.get(..1)?,
        "filter" | "map" => args.get(1..)?,
        "zip" => args.as_ref(),
        _ => return None,
    };
    if let [input] = inputs {
        return match resolve_expr(input, scope)? {
            value @ Binding::Deferred(_) => Some(value),
            Binding::Uncertain(u) if !u.deferred.is_empty() => Some(Binding::Uncertain(u)),
            _ => None,
        };
    }
    let joined = deferred_inputs(inputs.iter(), scope);
    (!joined.deferred.is_empty()).then_some(Binding::Uncertain(joined))
}

// An imported adapter may return a lazy view of any of its inputs. Keep
// both the deferred origins and the result's external provenance.
pub(super) fn deferred_arguments(call: &ExprCall, scope: &Scope) -> CeleryUncertain {
    let args = call
        .arguments
        .args
        .iter()
        .chain(call.arguments.keywords.iter().map(|kw| &kw.value));
    deferred_inputs(args, scope)
}

pub(super) fn external_result(call: &ExprCall, scope: &Scope) -> Binding {
    let mut joined = deferred_arguments(call, scope);
    if joined.deferred.is_empty() {
        Binding::External
    } else {
        joined.external = true;
        Binding::Uncertain(joined)
    }
}

fn deferred_inputs<'a>(inputs: impl Iterator<Item = &'a Expr>, scope: &Scope) -> CeleryUncertain {
    let mut joined = CeleryUncertain::default();
    for input in inputs {
        match resolve_expr(input, scope) {
            Some(Binding::Deferred(body)) => {
                joined.deferred.insert(body.expr.start().to_u32(), body);
            }
            Some(Binding::Uncertain(u)) => joined.deferred.extend(u.deferred),
            _ => {}
        }
    }
    joined
}

// An early exit can skip all work after a generator function's first yield.
pub(super) fn loop_mode(body: &[ruff_python_ast::Stmt]) -> Consumption {
    use ruff_python_ast::visitor::{self, Visitor};
    use ruff_python_ast::Stmt;

    struct Exit(bool);
    impl<'ast> Visitor<'ast> for Exit {
        fn visit_stmt(&mut self, stmt: &'ast Stmt) {
            match stmt {
                Stmt::Break(_) | Stmt::Return(_) | Stmt::Raise(_) => self.0 = true,
                Stmt::FunctionDef(_) | Stmt::ClassDef(_) => {}
                _ => visitor::walk_stmt(self, stmt),
            }
        }
    }
    let mut exit = Exit(false);
    for stmt in body {
        exit.visit_stmt(stmt);
        if exit.0 {
            return Consumption::Partial;
        }
    }
    Consumption::Full
}
