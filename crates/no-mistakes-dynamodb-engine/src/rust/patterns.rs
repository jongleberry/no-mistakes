use super::flow::name;
use crate::flow_index::FlowIndex;
use syn::visit::Visit;
use syn::{BinOp, Expr, ExprClosure, ExprReference};

pub(super) fn closure(flow: &mut FlowIndex, closure: &ExprClosure) {
    flow.in_callback(|flow| {
        for input in &closure.inputs {
            super::control_flow::pattern(flow, input);
        }
        flow.visit_expr(&closure.body);
    });
}

/// Whether an operator writes its left side, such as `+=` or `<<=`.
pub(super) fn assigns(op: &BinOp) -> bool {
    matches!(
        op,
        BinOp::AddAssign(_)
            | BinOp::SubAssign(_)
            | BinOp::MulAssign(_)
            | BinOp::DivAssign(_)
            | BinOp::RemAssign(_)
            | BinOp::BitXorAssign(_)
            | BinOp::BitAndAssign(_)
            | BinOp::BitOrAssign(_)
            | BinOp::ShlAssign(_)
            | BinOp::ShrAssign(_)
    )
}

/// Whoever gets `&mut total` may write it.
pub(super) fn reference(flow: &mut FlowIndex, reference: &ExprReference) {
    if let (Some(_), Expr::Path(path)) = (&reference.mutability, &*reference.expr) {
        if let Some(id) = path.path.get_ident() {
            flow.write_untracked(&id.to_string());
        }
    }
}

/// `for item in &mut items` can change each item, but takes none off the list.
pub(super) fn iterated(expr: &Expr) -> &Expr {
    match expr {
        Expr::Reference(reference) => &reference.expr,
        expr => expr,
    }
}

/// Records the names that a destructuring assignment such as `(a, b) = next` writes.
pub(super) fn write_targets(flow: &mut FlowIndex, target: &Expr) {
    match target {
        Expr::Tuple(tuple) => write_all(flow, &tuple.elems),
        Expr::Array(array) => write_all(flow, &array.elems),
        Expr::Call(tuple_struct) => write_all(flow, &tuple_struct.args),
        Expr::Struct(object) => write_all(flow, object.fields.iter().map(|field| &field.expr)),
        _ => {
            if let Some(id) = name(target) {
                flow.write_untracked(&id);
            }
        }
    }
}

fn write_all<'a>(flow: &mut FlowIndex, targets: impl IntoIterator<Item = &'a Expr>) {
    for target in targets {
        write_targets(flow, target);
    }
}
