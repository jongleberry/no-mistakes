//! Resolve loop-carried executor aliases before recording any awaits.
use super::{control, scope::Handle, Flow};
use syn::visit::Visit;
use syn::{ExprForLoop, ExprWhile};

pub(super) fn visit_while(flow: &mut Flow, expr: &ExprWhile) {
    let patterns = super::scope::let_patterns(&expr.cond);
    let body = |flow: &mut Flow| {
        let pushed = !patterns.is_empty();
        if pushed {
            flow.scopes.push(
                patterns
                    .iter()
                    .flat_map(|pattern| super::mutations::bindings(pattern))
                    .map(|name| (name.clone(), Handle::Unknown))
                    .collect(),
            );
        }
        flow.visit_block(&expr.body);
        if pushed {
            flow.scopes.pop();
        }
    };
    stabilize(flow, |flow| {
        flow.visit_expr(&expr.cond);
        if !flow.dead {
            body(flow);
        }
    });
    flow.nested(|flow| flow.visit_expr(&expr.cond));
    if flow.dead {
        flow.may_exit = true;
        return;
    }
    control::isolate(flow, |flow| body(flow));
}

pub(super) fn visit_for(flow: &mut Flow, expr: &ExprForLoop) {
    flow.nested(|flow| flow.visit_expr(&expr.expr));
    if flow.dead {
        flow.may_exit = true;
        return;
    }
    let names = super::mutations::bindings(&expr.pat);
    flow.scopes.push(
        names
            .into_iter()
            .map(|name| (name, Handle::Unknown))
            .collect(),
    );
    repeat(flow, |flow| flow.visit_block(&expr.body));
    flow.scopes.pop();
}

pub(super) fn repeat(flow: &mut Flow, body: impl Fn(&mut Flow)) {
    stabilize(flow, &body);
    control::isolate(flow, body);
}

pub(super) fn stabilize(flow: &mut Flow, body: impl Fn(&mut Flow)) {
    // Nested loops participate in the outer transfer once per pass. They
    // compute their own entry states when recording the real executions.
    if flow.probing {
        return;
    }
    flow.probing = true;
    let returns = flow.returns.take();
    let may_exit = flow.may_exit;
    loop {
        let mut header = flow.scopes.clone();
        control::isolate(flow, &body);
        let mut changed = false;
        for (before, after) in header.iter_mut().zip(&flow.scopes) {
            for (name, slot) in before {
                if let Some(joined @ Handle::Ambiguous { .. }) = after.get(name) {
                    changed |= slot != joined;
                    *slot = joined.clone();
                }
            }
        }
        // Only transaction sets grow here, bounded by the syntactic
        // transaction origins. Query builders can append binds forever.
        flow.scopes = header;
        if !changed {
            break;
        }
    }
    flow.returns = returns;
    flow.may_exit = may_exit;
    flow.probing = false;
}
