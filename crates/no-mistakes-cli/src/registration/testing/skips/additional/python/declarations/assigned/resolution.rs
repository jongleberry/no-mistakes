use super::super::super::marks;
use super::{Expr, Mark, Reader};

// For f = deco(f), inspect the same body and known marks as @deco.
// An opaque wrapper does not establish identity under a second name.
pub(super) fn resolve(
    reader: &Reader,
    decorators: Vec<&Expr>,
    same_name: bool,
) -> Option<(Vec<Mark>, bool)> {
    let mut opaque = false;
    let mut marks = Vec::new();
    for decorator in decorators.into_iter().rev() {
        let name = reader
            .alias(decorator)
            .unwrap_or_else(|| reader.name(decorator));
        if decorator.is_if_expr() || name == marks::UNKNOWN {
            return None;
        }
        if name == "functools.wraps" {
            continue;
        }
        if marks::is_decorator(&name) {
            marks.push((reader.line(decorator), name));
        } else if same_name {
            opaque = true;
        } else {
            return None;
        }
    }
    Some((marks, opaque))
}

pub(super) fn root_name(mut expr: &Expr) -> Option<&str> {
    while let Expr::Attribute(attr) = expr {
        expr = &attr.value;
    }
    expr.as_name_expr().map(|name| name.id.as_str())
}
