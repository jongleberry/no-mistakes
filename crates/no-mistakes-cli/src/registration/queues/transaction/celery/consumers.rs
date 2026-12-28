use super::bindings::{resolve_expr, Binding, Scope};
use super::calls::CallFinder;
use super::scope::CeleryUncertain;
use ruff_python_ast::{CmpOp, Expr, ExprCall, ExprCompare};
use std::rc::Rc;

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

pub(super) fn consumption(call: &ExprCall, scope: &Scope) -> Option<Consumption> {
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

pub(super) fn adapter_inputs<'a>(name: &str, call: &'a ExprCall) -> Option<&'a [Expr]> {
    let args = &call.arguments.args;
    Some(match name {
        "iter" => args.get(..1)?,
        "enumerate" => std::slice::from_ref(call.arguments.find_argument_value("iterable", 0)?),
        "filter" | "map" => args.get(1..)?,
        "zip" => args.as_ref(),
        _ => return None,
    })
}

// Adapters are lazy. Multi-input map and zip can stop when any input runs
// out, so preserve every deferred body but do not assume it runs to completion.
pub(super) fn wrapped(name: &str, call: &ExprCall, scope: &Scope) -> Option<Binding> {
    let inputs = adapter_inputs(name, call)?;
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

// Keep every candidate, including generators that take no deferred inputs.
pub(super) fn uncertain_result(
    call: &ExprCall,
    scope: &Scope,
    callee: &CeleryUncertain,
) -> Option<Binding> {
    let mut result = deferred_arguments(call, scope);
    let mut expr = None;
    for helper in callee.helpers.iter().filter(|h| h.generator) {
        let node = expr.get_or_insert_with(|| Rc::new(Expr::Call(call.clone())));
        super::generators::Deferred::call(Rc::clone(node), *helper).insert(&mut result.deferred);
    }
    super::scope::resolve_uncertain_call(callee, result)
}

// The helper can return an argument, even without yielding itself.
pub(super) fn helper_result(call: &ExprCall, scope: &Scope) -> Option<Binding> {
    let joined = deferred_arguments(call, scope);
    (!joined.deferred.is_empty()).then_some(Binding::Uncertain(joined))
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
                body.insert(&mut joined.deferred);
            }
            Some(Binding::Uncertain(u)) => {
                Rc::make_mut(&mut joined.deferred).extend(Rc::unwrap_or_clone(u.deferred));
            }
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
