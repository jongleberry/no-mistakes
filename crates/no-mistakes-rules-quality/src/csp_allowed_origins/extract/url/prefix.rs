use super::super::scopes::LexicalScopes;
use crate::csp_allowed_origins::finite::FiniteExpr;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, Expression};

pub(super) fn finite_url_prefix(
    expr: &Expression<'_>,
    scopes: &LexicalScopes,
) -> Option<FiniteExpr> {
    match unwrap_ts_wrappers(expr) {
        Expression::TemplateLiteral(tpl) => {
            let mut acc = FiniteExpr::literal(String::new());
            for (idx, quasi) in tpl.quasis.iter().enumerate() {
                quasi.value.cooked?;
                let text = no_mistakes_ts_facts::ast::template_quasi_text(quasi).into_owned();
                if !text.is_empty() {
                    acc = FiniteExpr::concat(acc, FiniteExpr::literal(text))?;
                }
                let Some(inner) = tpl.expressions.get(idx) else {
                    break;
                };
                match scopes.eval_finite(inner) {
                    Some(part) => acc = FiniteExpr::concat(acc, part)?,
                    None => break,
                }
            }
            Some(acc)
        }
        Expression::BinaryExpression(bin) if bin.operator == BinaryOperator::Addition => {
            let mut ops = Vec::new();
            collect_add_operands(expr, &mut ops);
            let mut acc = FiniteExpr::literal(String::new());
            let mut any = false;
            for op in ops {
                let Some(part) = scopes.eval_finite(op) else {
                    break;
                };
                acc = FiniteExpr::concat(acc, part)?;
                any = true;
            }
            any.then_some(acc)
        }
        _ => None,
    }
}

fn collect_add_operands<'a>(expr: &'a Expression<'a>, out: &mut Vec<&'a Expression<'a>>) {
    match unwrap_ts_wrappers(expr) {
        Expression::BinaryExpression(bin) if bin.operator == BinaryOperator::Addition => {
            collect_add_operands(&bin.left, out);
            collect_add_operands(&bin.right, out);
        }
        other => out.push(other),
    }
}

pub(in crate::csp_allowed_origins) fn static_origin_prefix(prefix: &str) -> Option<String> {
    let trimmed = prefix.trim_start();
    let after_scheme = if let Some(rest) = trimmed.strip_prefix("//") {
        rest
    } else {
        let (scheme, rest) = trimmed.split_once("://")?;
        if !matches!(
            scheme.to_ascii_lowercase().as_str(),
            "http" | "https" | "ws" | "wss"
        ) {
            return None;
        }
        rest
    };
    after_scheme
        .contains(['/', '?', '#'])
        .then(|| trimmed.to_owned())
}

pub(in crate::csp_allowed_origins) fn is_guaranteed_non_third_party_prefix(prefix: &str) -> bool {
    let trimmed = prefix.trim_start();
    if (trimmed.starts_with('/') && trimmed.len() >= 2 && !trimmed.starts_with("//"))
        || trimmed.starts_with("./")
        || trimmed.starts_with("../")
        || trimmed.starts_with('?')
        || trimmed.starts_with('#')
    {
        return true;
    }
    trimmed.split_once(':').is_some_and(|(scheme, _)| {
        !scheme.is_empty()
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
            && !matches!(
                scheme.to_ascii_lowercase().as_str(),
                "http" | "https" | "ws" | "wss"
            )
    })
}

pub(in super::super) fn is_global_or_bare(callee: &Expression<'_>, names: &[&str]) -> bool {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(id) => names.contains(&id.name.as_str()),
        Expression::StaticMemberExpression(member) if !member.optional => {
            names.contains(&member.property.name.as_str())
                && matches!(
                    unwrap_ts_wrappers(&member.object),
                    Expression::Identifier(obj)
                        if matches!(obj.name.as_str(), "window" | "globalThis" | "self")
                )
        }
        _ => false,
    }
}
