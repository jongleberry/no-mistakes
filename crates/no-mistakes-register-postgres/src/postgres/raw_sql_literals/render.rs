use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, Expression, TemplateLiteral};

// A leading interpolation can supply a tracing comment. Let the parser judge
// the remaining literal, keeping placeholders for values inside the statement.
fn append_hole(out: &mut String, hole_index: &mut usize) {
    if out.trim_start().is_empty() {
        return;
    }
    *hole_index += 1;
    let _ = std::fmt::Write::write_fmt(out, format_args!("__nm_hole_{}", *hole_index));
}

pub(super) fn append_template_text(
    template: &TemplateLiteral<'_>,
    use_raw: bool,
    out: &mut String,
    hole_index: &mut usize,
) {
    for (index, quasi) in template.quasis.iter().enumerate() {
        if index > 0 {
            append_hole(out, hole_index);
        }
        if use_raw {
            out.push_str(quasi.value.raw.as_str());
        } else {
            out.push_str(&no_mistakes_ts_facts::ast::template_quasi_text(quasi));
        }
    }
}

pub(super) struct ConcatParts<'a> {
    pub(super) text: String,
    pub(super) has_string_like: bool,
    pub(super) has_dynamic: bool,
    pub(super) operands: Vec<&'a Expression<'a>>,
    pub(super) holes: Vec<&'a Expression<'a>>,
}

pub(super) fn collect_concat<'a>(expr: &'a Expression<'a>) -> ConcatParts<'a> {
    let mut parts = ConcatParts {
        text: String::new(),
        has_string_like: false,
        has_dynamic: false,
        operands: Vec::new(),
        holes: Vec::new(),
    };
    collect_concat_inner(expr, &mut parts, &mut 0);
    parts
}

fn collect_concat_inner<'a>(
    expr: &'a Expression<'a>,
    parts: &mut ConcatParts<'a>,
    hole_index: &mut usize,
) {
    match unwrap_ts_wrappers(expr) {
        Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Addition => {
            collect_concat_inner(&binary.left, parts, hole_index);
            collect_concat_inner(&binary.right, parts, hole_index);
        }
        Expression::StringLiteral(lit) => {
            parts.has_string_like = true;
            parts
                .text
                .push_str(&no_mistakes_ts_facts::ast::js_literal(lit));
            parts.operands.push(expr);
        }
        Expression::TemplateLiteral(template) => {
            parts.has_string_like = true;
            parts.has_dynamic |= !template.expressions.is_empty();
            append_template_text(template, false, &mut parts.text, hole_index);
            parts.operands.push(expr);
            parts.holes.extend(template.expressions.iter());
        }
        _ => {
            parts.has_dynamic = true;
            append_hole(&mut parts.text, hole_index);
            parts.operands.push(expr);
            parts.holes.push(expr);
        }
    }
}
