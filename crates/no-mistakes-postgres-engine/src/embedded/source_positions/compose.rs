use super::super::tags;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, Expression};
use oxc_span::GetSpan;

/// Merge source positions for `left + right` static SQL.
///
/// Concatenation drops the physical newline between operands, so each operand
/// keeps its own source line instead of the declaration line.
pub(super) fn try_append(
    expr: &Expression<'_>,
    source: &str,
    anchor: usize,
    anchor_line: u32,
    spliced: Option<(&super::Expansions, &str)>,
    out: &mut super::Positions,
) -> bool {
    let saved = snapshot(out);
    let mut rendered = String::new();
    let ok = append_expr(
        expr,
        source,
        anchor,
        anchor_line,
        spliced,
        &mut rendered,
        out,
    ) && spliced.is_none_or(|(_, sql)| super::newlines(&rendered) == super::newlines(sql));
    if ok {
        return true;
    }
    *out = saved;
    false
}

fn append_expr(
    expr: &Expression<'_>,
    source: &str,
    anchor: usize,
    anchor_line: u32,
    spliced: Option<(&super::Expansions, &str)>,
    rendered: &mut String,
    out: &mut super::Positions,
) -> bool {
    let expr = unwrap_ts_wrappers(expr);
    let start = expr.span().start as usize;
    if start < anchor {
        return false;
    }
    let line = anchor_line + super::newlines(&source[anchor..start]);
    match expr {
        Expression::StringLiteral(literal) => {
            let raw = &source[literal.span.start as usize + 1..literal.span.end as usize - 1];
            let decoded = no_mistakes_ts_facts::ast::js_literal(literal);
            out.append(raw, decoded.as_ref(), line, false);
            rendered.push_str(decoded.as_ref());
            true
        }
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            if let Some(quasi) = template.quasis.first() {
                rendered.push_str(&tags::quasi_text(quasi, false));
            }
            super::template_positions(template, source, line, out, false, None);
            true
        }
        Expression::TemplateLiteral(template) => {
            let Some((expansions, _)) = spliced else {
                return false;
            };
            let mut part = String::new();
            if super::template::render(template, expansions, &mut part) {
                super::template_positions(template, source, line, out, false, Some(expansions));
                rendered.push_str(&part);
                true
            } else if let Some(raw) = super::super::unpublished_sql_text(expr) {
                super::template_positions(template, source, line, out, false, None);
                rendered.push_str(&raw);
                true
            } else {
                false
            }
        }
        Expression::TaggedTemplateExpression(tagged) => {
            let raw_mode = tags::is_string_raw_tag_spelling(&tagged.tag);
            let line = line
                + super::newlines(
                    &source[tagged.span.start as usize..tagged.quasi.span.start as usize],
                );
            let expansions = spliced.map(|(expansions, _)| expansions).filter(|exp| {
                tagged
                    .quasi
                    .expressions
                    .iter()
                    .any(|hole| exp.contains_key(&hole.span().start))
            });
            if let Some(expansions) = expansions {
                for (index, quasi) in tagged.quasi.quasis.iter().enumerate() {
                    rendered.push_str(&tags::quasi_text(quasi, raw_mode));
                    if let Some(hole) = tagged.quasi.expressions.get(index) {
                        if let Some(text) = expansions.get(&hole.span().start) {
                            rendered.push_str(text);
                        }
                    }
                }
                super::template_positions(
                    &tagged.quasi,
                    source,
                    line,
                    out,
                    raw_mode,
                    Some(expansions),
                );
                true
            } else {
                let Some(raw) = super::super::unpublished_sql_text(expr) else {
                    return false;
                };
                rendered.push_str(&raw);
                super::template_positions(&tagged.quasi, source, line, out, raw_mode, None);
                true
            }
        }
        Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Addition => {
            append_expr(
                &binary.left,
                source,
                anchor,
                anchor_line,
                spliced,
                rendered,
                out,
            ) && append_expr(
                &binary.right,
                source,
                anchor,
                anchor_line,
                spliced,
                rendered,
                out,
            )
        }
        _ => false,
    }
}

fn snapshot(out: &super::Positions) -> super::Positions {
    super::Positions {
        positions: out.positions.clone(),
        line: out.line,
        column: out.column,
        origin: out.origin,
        placeholder_offset: out.placeholder_offset,
        inserted: out.inserted,
    }
}
