//! `` Bun.$`...` `` templates and the chains built on them.

use super::bun::{resolve_bun_callee, BunCallee};
use super::context::SpawnContext;
use super::launch::shell_launch;
use super::literals::{literal_string, string_or_template_arg, template_literal_text};
use super::SpawnEdge;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, TaggedTemplateExpression, TemplateLiteral};

pub(super) fn extract_bun_shell_chain<'a>(
    call: &'a CallExpression<'a>,
    semantic: Option<&oxc_semantic::Semantic<'_>>,
) -> Option<(&'a TaggedTemplateExpression<'a>, Option<String>)> {
    let mut cwd_calls = Vec::new();
    let mut current_callee = unwrap_ts_wrappers(&call.callee);
    let mut current_args = &call.arguments;
    loop {
        let Expression::StaticMemberExpression(member) = current_callee else {
            return None;
        };
        if member.property.name == "cwd" {
            cwd_calls.push(string_or_template_arg(current_args, 0));
        }
        match unwrap_ts_wrappers(&member.object) {
            Expression::TaggedTemplateExpression(tagged) => {
                if resolve_bun_callee(semantic, &tagged.tag, 0) != Some(BunCallee::Shell) {
                    return None;
                }
                return Some((tagged, cwd_calls.into_iter().find_map(|c| c)));
            }
            Expression::CallExpression(inner) => {
                current_callee = unwrap_ts_wrappers(&inner.callee);
                current_args = &inner.arguments;
            }
            _ => return None,
        }
    }
}

pub(super) fn bun_template(
    template: &TemplateLiteral<'_>,
    cwd: Option<&str>,
    offset: u32,
    ctx: &SpawnContext<'_>,
    out: &mut Vec<SpawnEdge>,
) {
    // Only whitespace authored in a quasi separates arguments.
    let mut words = Vec::new();
    let mut word = String::new();
    for (index, quasi) in template.quasis.iter().enumerate() {
        if quasi.value.cooked.is_none() {
            return;
        }
        for ch in no_mistakes_ts_facts::ast::template_quasi_text(quasi).chars() {
            if ch.is_whitespace() {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            } else {
                word.push(ch);
            }
        }
        if let Some(expr) = template.expressions.get(index) {
            match unwrap_ts_wrappers(expr) {
                Expression::TemplateLiteral(inner) if inner.expressions.is_empty() => {
                    word.push_str(&template_literal_text(inner));
                }
                _ => word.push_str(literal_string(expr).as_deref().unwrap_or("$__expr")),
            }
        }
    }
    words.push(word);
    let launch = shell_launch(words.iter().map(String::as_str), &|token| {
        ctx.resolve(token, cwd).is_some()
    });
    ctx.push(launch, cwd, Some(offset), out);
}
