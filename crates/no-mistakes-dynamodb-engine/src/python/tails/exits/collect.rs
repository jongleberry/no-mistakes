use super::transfers::transfers;
use crate::python::retry::{name, subset};
use ruff_python_ast::{helpers::any_over_expr, Expr, ExprCall, Operator, Stmt};

pub(super) enum Store<'a> {
    No,
    // Appended, merged, keyed, or written to a field.
    Adds,
    // A plain assignment that the next failing chunk repeats.
    Over(&'a str, &'a Expr),
}

pub(super) fn collects<'a>(
    stmt: &'a Stmt,
    holding: [&str; 2],
    out: &str,
    key: &str,
    is_outer: &impl Fn(&str) -> bool,
) -> Store<'a> {
    let is_val = |e: &Expr| name(e).is_some_and(|id| holding.contains(&id)) || subset(e, out, key);
    if let Some(store) = overwrite(stmt, &is_val, is_outer) {
        return store;
    }
    if collects_with(stmt, &is_val, is_outer) {
        Store::Adds
    } else {
        Store::No
    }
}

fn overwrite<'a>(
    stmt: &'a Stmt,
    is_val: &dyn Fn(&Expr) -> bool,
    is_outer: &dyn Fn(&str) -> bool,
) -> Option<Store<'a>> {
    let Stmt::Assign(a) = stmt else { return None };
    let mut slot = None;
    for target in &a.targets {
        if !transfers(&a.value, is_val) || !root_name(target).is_some_and(is_outer) {
            continue;
        }
        // A key or index keeps the earlier entries. Fields are not tracked.
        let Some(id) = name(target).filter(|id| !reads(&a.value, id)) else {
            return Some(Store::Adds);
        };
        slot = Some(Store::Over(id, &a.value));
    }
    slot
}

fn reads(value: &Expr, id: &str) -> bool {
    any_over_expr(value, |e| name(e) == Some(id))
}

// Inside a copy loop, a plain overwrite keeps only the last element.
fn replaces_outer(
    stmt: &Stmt,
    is_val: &dyn Fn(&Expr) -> bool,
    is_outer: &dyn Fn(&str) -> bool,
) -> bool {
    let Some(Store::Over(target, value)) = overwrite(stmt, is_val, is_outer) else {
        return false;
    };
    !reads(value, target)
}

fn collects_with(
    stmt: &Stmt,
    is_val: &dyn Fn(&Expr) -> bool,
    is_outer: &dyn Fn(&str) -> bool,
) -> bool {
    match stmt {
        Stmt::Expr(e) => e
            .value
            .as_call_expr()
            .is_some_and(|c| method_collects(c, is_val, is_outer)),
        Stmt::Assign(a) => {
            transfers(&a.value, is_val)
                && a.targets.iter().any(|t| root_name(t).is_some_and(is_outer))
        }
        Stmt::AugAssign(a) => {
            matches!(a.op, Operator::Add | Operator::BitOr)
                && transfers(&a.value, is_val)
                && root_name(&a.target).is_some_and(is_outer)
        }
        Stmt::For(f) if transfers(&f.iter, is_val) => {
            let mut vars = Vec::new();
            super::super::collect_target(&f.target, &mut vars);
            let in_loop = |e: &Expr| is_val(e) || name(e).is_some_and(|id| vars.contains(&id));
            f.body.iter().any(|s| {
                collects_with(s, &in_loop, is_outer) && !replaces_outer(s, &in_loop, is_outer)
            })
        }
        _ => false,
    }
}

fn method_collects(
    c: &ExprCall,
    is_val: &dyn Fn(&Expr) -> bool,
    is_outer: &dyn Fn(&str) -> bool,
) -> bool {
    let Some(attr) = c.func.as_attribute_expr() else {
        return false;
    };
    if !root_name(&attr.value).is_some_and(is_outer) {
        return false;
    }
    match attr.attr.as_str() {
        "append" | "extend" => c
            .arguments
            .args
            .first()
            .is_some_and(|a| transfers(a, is_val)),
        "update" => {
            c.arguments
                .args
                .first()
                .is_some_and(|a| transfers(a, is_val))
                || c.arguments
                    .keywords
                    .iter()
                    .any(|k| transfers(&k.value, is_val))
        }
        _ => false,
    }
}

pub(super) fn root_name(mut expr: &Expr) -> Option<&str> {
    loop {
        match expr {
            Expr::Name(n) => return Some(n.id.as_str()),
            Expr::Attribute(a) => expr = &a.value,
            Expr::Subscript(s) => expr = &s.value,
            Expr::Call(c) => expr = &c.func,
            _ => return None,
        }
    }
}
