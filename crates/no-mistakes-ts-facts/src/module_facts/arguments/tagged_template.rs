//! Tagged template command projection and chained `.cwd(...)` extraction (e.g. `Bun.$`).
use super::{ArgumentValue, ArgumentValues, FxHashMap, Projector};
use oxc_ast::{
    ast::{Argument, Expression, TaggedTemplateExpression},
    AstKind,
};
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use oxc_syntax::node::NodeId;
use serde_json::Value;

const MAX_TEMPLATE_LEN: usize = 4096;

pub(super) fn collect_values(
    projector: &mut Projector<'_, '_>,
    node: NodeId,
    tagged: &TaggedTemplateExpression<'_>,
) -> ArgumentValues {
    let mut values = vec![command_value(projector, tagged)];
    if cwd_argument(projector.semantic, node).is_some() {
        values.push(ArgumentValue::Object(FxHashMap::default()));
    }
    ArgumentValues {
        values,
        spread_from: None,
        path: None,
    }
}

fn command_value(
    projector: &mut Projector<'_, '_>,
    tagged: &TaggedTemplateExpression<'_>,
) -> ArgumentValue {
    let mut out = String::new();
    let mut quote = None;
    for (index, quasi) in tagged.quasi.quasis.iter().enumerate() {
        if quasi.value.cooked.is_none() {
            return ArgumentValue::Unknown;
        }
        let literal = crate::ast::template_quasi_text(quasi);
        for ch in literal.chars().filter(|ch| matches!(ch, '\'' | '"')) {
            if quote == Some(ch) {
                quote = None;
            } else if quote.is_none() {
                quote = Some(ch);
            }
        }
        out.push_str(&literal);
        if out.len() > MAX_TEMPLATE_LEN {
            return ArgumentValue::Unknown;
        }
        if let Some(expr) = tagged.quasi.expressions.get(index) {
            // Close any enclosing quote, append one literal fragment, then reopen it.
            // Adjacent fragments still form a single word in the shell lexer.
            if let Some(delimiter) = quote {
                out.push(delimiter);
            }
            out.push('\'');
            match projector.value(expr, 0) {
                ArgumentValue::Scalar(Value::String(text)) => {
                    if text.len() > MAX_TEMPLATE_LEN {
                        return ArgumentValue::Unknown;
                    }
                    out.push_str(&text.replace('\'', "'\"'\"'"));
                }
                ArgumentValue::Scalar(Value::Number(num)) => out.push_str(&num.to_string()),
                ArgumentValue::Scalar(Value::Bool(flag)) => {
                    out.push_str(if flag { "true" } else { "false" });
                }
                // NUL cannot occur in a process argument. Keep the word
                // boundary without colliding with a literal shell variable.
                _ => out.push('\0'),
            }
            out.push('\'');
            if let Some(delimiter) = quote {
                out.push(delimiter);
            }
            if out.len() > MAX_TEMPLATE_LEN {
                return ArgumentValue::Unknown;
            }
        }
    }
    ArgumentValue::Scalar(Value::String(out))
}

/// Records a chained `.cwd(...)` path origin on a tagged template expression.
pub(super) fn record_cwd<'a>(
    projector: &mut Projector<'a, '_>,
    node: NodeId,
    tagged: &TaggedTemplateExpression<'a>,
    out: &mut super::PathProvenance,
) {
    if let Some(cwd_arg) = cwd_argument(projector.semantic, node) {
        projector.call_offset = tagged.span.start;
        let origin =
            cwd_arg.map_or_else(super::PathOrigin::unknown, |expr| projector.path_of(expr));
        out.arg_member_paths
            .entry(tagged.span.start)
            .or_default()
            .push((1, "cwd".to_string(), origin));
    }
}

/// Returns `Some(arg_expr)` when a chained `.cwd(...)` call wraps this tagged template.
/// `Some(None)` means `.cwd()` was called without a plain expression argument.
pub(super) fn cwd_argument<'a>(
    semantic: &Semantic<'a>,
    tagged_node: NodeId,
) -> Option<Option<&'a Expression<'a>>> {
    let nodes = semantic.nodes();
    let mut current = tagged_node;
    let mut found = None;
    loop {
        let current_span = nodes.kind(current).span();
        let parent = nodes.parent_id(current);
        match nodes.kind(parent) {
            AstKind::ParenthesizedExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSSatisfiesExpression(_) => {
                current = parent;
            }
            AstKind::StaticMemberExpression(member) if member.object.span() == current_span => {
                let call_node = nodes.parent_id(parent);
                let AstKind::CallExpression(call) = nodes.kind(call_node) else {
                    break;
                };
                if call.callee.get_inner_expression().span() != member.span {
                    break;
                }
                if member.property.name == "cwd" {
                    found = Some(call.arguments.first().and_then(Argument::as_expression));
                }
                current = call_node;
            }
            _ => break,
        }
    }
    found
}
