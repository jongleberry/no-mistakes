//! Whether a Python value holds the items that `is_val` expressions hold.
use crate::python::retry::name;
use ruff_python_ast::{Expr, ExprCall, Operator};

fn any_transfers(elts: &[Expr], is_val: &dyn Fn(&Expr) -> bool) -> bool {
    elts.iter().any(|e| transfers(e, is_val))
}

pub(super) fn transfers(expr: &Expr, is_val: &dyn Fn(&Expr) -> bool) -> bool {
    if is_val(expr) {
        return true;
    }
    match expr {
        Expr::Subscript(s) => transfers(&s.value, is_val),
        Expr::Starred(s) => transfers(&s.value, is_val),
        Expr::List(l) => any_transfers(&l.elts, is_val),
        Expr::Tuple(t) => any_transfers(&t.elts, is_val),
        Expr::Dict(d) => d.items.iter().any(|item| transfers(&item.value, is_val)),
        Expr::BinOp(b) if matches!(b.op, Operator::Add | Operator::BitOr) => {
            transfers(&b.left, is_val) || transfers(&b.right, is_val)
        }
        Expr::ListComp(c) => comp_transfers(&c.generators, &c.elt, is_val),
        Expr::Generator(c) => comp_transfers(&c.generators, &c.elt, is_val),
        Expr::DictComp(c) => comp_transfers(&c.generators, &c.value, is_val),
        Expr::Call(c) => call_transfers(c, is_val),
        _ => false,
    }
}

fn call_transfers(c: &ExprCall, is_val: &dyn Fn(&Expr) -> bool) -> bool {
    let first_transfers = || {
        c.arguments
            .args
            .first()
            .is_some_and(|a| transfers(a, is_val))
    };
    match c.func.as_ref() {
        Expr::Attribute(a)
            if matches!(
                a.attr.as_str(),
                "get" | "values" | "items" | "copy" | "pop" | "popitem"
            ) =>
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
            first_transfers()
        }
        Expr::Name(n) if matches!(n.id.as_str(), "list" | "dict" | "tuple") => first_transfers(),
        Expr::Name(n) if n.id.as_str() == "chain" => any_transfers(&c.arguments.args, is_val),
        Expr::Attribute(a) if a.attr.as_str() == "chain" && name(&a.value) == Some("itertools") => {
            any_transfers(&c.arguments.args, is_val)
        }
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
