use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, Expression, TemplateLiteral};

pub(super) fn append_template_text(
    template: &TemplateLiteral<'_>,
    use_raw: bool,
    out: &mut String,
    hole_index: &mut usize,
) {
    for (index, quasi) in template.quasis.iter().enumerate() {
        if index > 0 {
            *hole_index += 1;
            let _ = std::fmt::Write::write_fmt(out, format_args!("__nm_hole_{}", *hole_index));
        }
        if use_raw {
            out.push_str(quasi.value.raw.as_str());
        } else {
            out.push_str(&no_mistakes_ts_facts::ast::template_quasi_text(quasi));
        }
    }
}

pub(super) fn collect_static_concat<'a>(
    expr: &'a Expression<'a>,
    out: &mut String,
    hole_index: &mut usize,
    holes: &mut Vec<&'a Expression<'a>>,
) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(lit) => {
            out.push_str(&no_mistakes_ts_facts::ast::js_literal(lit));
            true
        }
        Expression::TemplateLiteral(template) => {
            append_template_text(template, false, out, hole_index);
            holes.extend(template.expressions.iter());
            true
        }
        Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Addition => {
            collect_static_concat(&binary.left, out, hole_index, holes)
                && collect_static_concat(&binary.right, out, hole_index, holes)
        }
        _ => false,
    }
}
