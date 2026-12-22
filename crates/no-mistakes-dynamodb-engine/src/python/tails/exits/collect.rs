use crate::python::retry::{name, subset};
use ruff_python_ast::{Expr, Operator, Stmt};

pub(super) fn collects(
    stmt: &Stmt,
    pending: &str,
    out: &str,
    key: &str,
    is_outer: &impl Fn(&str) -> bool,
) -> bool {
    let is_val = |e: &Expr| name(e) == Some(pending) || subset(e, out, key);
    collects_with(stmt, &is_val, is_outer)
}

fn collects_with(
    stmt: &Stmt,
    is_val: &dyn Fn(&Expr) -> bool,
    is_outer: &dyn Fn(&str) -> bool,
) -> bool {
    match stmt {
        Stmt::Expr(e) => e.value.as_call_expr().is_some_and(|c| {
            let Some(attr) = c.func.as_attribute_expr() else {
                return false;
            };
            if !root_name(&attr.value).is_some_and(is_outer) {
                return false;
            }
            match attr.attr.as_str() {
                "append" | "extend" | "add" => c
                    .arguments
                    .args
                    .first()
                    .is_some_and(|a| transfers(a, is_val)),
                "insert" => c
                    .arguments
                    .args
                    .get(1)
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
        }),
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
            f.body.iter().any(|s| collects_with(s, &in_loop, is_outer))
        }
        _ => false,
    }
}

fn transfers(expr: &Expr, is_val: &dyn Fn(&Expr) -> bool) -> bool {
    if is_val(expr) {
        return true;
    }
    match expr {
        Expr::Subscript(s) => transfers(&s.value, is_val),
        Expr::Starred(s) => transfers(&s.value, is_val),
        Expr::List(l) => l.elts.iter().any(|e| transfers(e, is_val)),
        Expr::Tuple(t) => t.elts.iter().any(|e| transfers(e, is_val)),
        Expr::Set(s) => s.elts.iter().any(|e| transfers(e, is_val)),
        Expr::Dict(d) => d.items.iter().any(|item| transfers(&item.value, is_val)),
        Expr::BinOp(b) if matches!(b.op, Operator::Add | Operator::BitOr) => {
            transfers(&b.left, is_val) || transfers(&b.right, is_val)
        }
        Expr::ListComp(c) => comp_transfers(&c.generators, &c.elt, is_val),
        Expr::SetComp(c) => comp_transfers(&c.generators, &c.elt, is_val),
        Expr::Generator(c) => comp_transfers(&c.generators, &c.elt, is_val),
        Expr::DictComp(c) => comp_transfers(&c.generators, &c.value, is_val),
        Expr::Call(c) => match c.func.as_ref() {
            Expr::Attribute(a)
                if matches!(a.attr.as_str(), "get" | "values" | "items" | "copy") =>
            {
                transfers(&a.value, is_val)
            }
            Expr::Attribute(a)
                if a.attr.as_str() == "from_iterable"
                    && (name(&a.value) == Some("chain")
                        || a.value
                            .as_attribute_expr()
                            .is_some_and(|x| x.attr.as_str() == "chain")) =>
            {
                c.arguments
                    .args
                    .first()
                    .is_some_and(|a| transfers(a, is_val))
            }
            Expr::Name(n) if matches!(n.id.as_str(), "list" | "dict" | "tuple" | "set") => c
                .arguments
                .args
                .first()
                .is_some_and(|a| transfers(a, is_val)),
            _ => false,
        },
        _ => false,
    }
}

fn comp_transfers(
    generators: &[ruff_python_ast::Comprehension],
    elt: &Expr,
    is_val: &dyn Fn(&Expr) -> bool,
) -> bool {
    if generators.is_empty() || generators.iter().any(|g| !g.ifs.is_empty()) {
        return false;
    }
    let mut vars = Vec::new();
    for g in generators {
        let cur = |e: &Expr| is_val(e) || name(e).is_some_and(|id| vars.contains(&id));
        if !transfers(&g.iter, &cur) {
            return false;
        }
        super::super::collect_target(&g.target, &mut vars);
    }
    let in_comp = |e: &Expr| is_val(e) || name(e).is_some_and(|id| vars.contains(&id));
    transfers(elt, &in_comp)
}

fn root_name(mut expr: &Expr) -> Option<&str> {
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
