use super::dockerfile_param::{expand_word_depth, unescape_single};
use crate::fx::FxHashMap;
use tree_sitter::Node;

pub(super) const MAX_EXPANDED_BYTES: usize = 64 * 1024;
pub(super) const MAX_SCOPE_BYTES: usize = 256 * 1024;
const MAX_VAR_DEPTH: usize = 8;

pub(super) type ArgScope = FxHashMap<String, Option<String>>;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ExpandError {
    Unresolved(String),
    BudgetExceeded,
}

struct ExpandCtx<'a> {
    source: &'a str,
    double_quoted: bool,
    primary: &'a ArgScope,
    fallback: Option<&'a ArgScope>,
}

pub(super) fn eval_var_expr(
    expr: &str,
    primary: &ArgScope,
    fallback: Option<&ArgScope>,
) -> Result<String, ExpandError> {
    eval_var_expr_depth(expr, primary, fallback, 0)
}

pub(super) fn eval_var_expr_depth(
    expr: &str,
    primary: &ArgScope,
    fallback: Option<&ArgScope>,
    depth: usize,
) -> Result<String, ExpandError> {
    if depth > MAX_VAR_DEPTH {
        return Err(ExpandError::BudgetExceeded);
    }
    let bytes = expr.as_bytes();
    let mut name_end = 0;
    while name_end < bytes.len()
        && (bytes[name_end].is_ascii_alphanumeric() || bytes[name_end] == b'_')
        && (name_end > 0 || !bytes[name_end].is_ascii_digit())
    {
        name_end += 1;
    }
    let (name, rest) = (&expr[..name_end], &expr[name_end..]);
    if name.is_empty() {
        return Err(ExpandError::Unresolved(expr.to_owned()));
    }
    let val = lookup(name, primary, fallback);
    if let Some(default) = rest.strip_prefix(":-") {
        return match val {
            Some(v) if !v.is_empty() => Ok(v.to_owned()),
            _ => expand_word_depth(default, false, primary, fallback, depth + 1),
        };
    }
    if let Some(alt) = rest.strip_prefix(":+") {
        return match val {
            Some(v) if !v.is_empty() => expand_word_depth(alt, false, primary, fallback, depth + 1),
            _ => Ok(String::new()),
        };
    }
    if let Some(default) = rest.strip_prefix('-') {
        return match val {
            Some(v) => Ok(v.to_owned()),
            None => expand_word_depth(default, false, primary, fallback, depth + 1),
        };
    }
    if let Some(alt) = rest.strip_prefix('+') {
        return if val.is_some() {
            expand_word_depth(alt, false, primary, fallback, depth + 1)
        } else {
            Ok(String::new())
        };
    }
    if rest.is_empty() {
        return val
            .map(str::to_owned)
            .ok_or_else(|| ExpandError::Unresolved(name.to_owned()));
    }
    Err(ExpandError::Unresolved(expr.to_owned()))
}

fn lookup<'a>(
    name: &str,
    primary: &'a ArgScope,
    fallback: Option<&'a ArgScope>,
) -> Option<&'a str> {
    if let Some(entry) = primary.get(name) {
        return entry.as_deref();
    }
    fallback
        .and_then(|scope| scope.get(name))
        .and_then(Option::as_deref)
}

pub(super) fn push_bounded(out: &mut String, segment: &str) -> Result<(), ExpandError> {
    if out.len().saturating_add(segment.len()) > MAX_EXPANDED_BYTES {
        return Err(ExpandError::BudgetExceeded);
    }
    out.push_str(segment);
    Ok(())
}

pub(super) fn expand_ast_node(
    node: Node<'_>,
    source: &str,
    primary: &ArgScope,
    fallback: Option<&ArgScope>,
) -> Result<String, ExpandError> {
    let raw = &source[node.byte_range()];
    if node.kind() == "single_quoted_string"
        || (node.kind() == "image_spec" && raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\''))
    {
        if raw.len() > MAX_EXPANDED_BYTES {
            return Err(ExpandError::BudgetExceeded);
        }
        return Ok(unescape_single(raw));
    }
    let double_quoted = node.kind() == "double_quoted_string"
        || (node.kind() == "image_spec" && raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"'));
    let start = node.start_byte() + usize::from(double_quoted && raw.starts_with('"'));
    let end = node.end_byte() - usize::from(double_quoted && raw.ends_with('"') && raw.len() >= 2);
    let ctx = ExpandCtx { source, double_quoted, primary, fallback };
    let mut out = String::new();
    collect_expanded(node, &ctx, start, end, &mut out)?;
    Ok(out)
}

fn collect_expanded(
    node: Node<'_>,
    ctx: &ExpandCtx<'_>,
    range_start: usize,
    range_end: usize,
    out: &mut String,
) -> Result<(), ExpandError> {
    let (mut cursor, mut pos) = (node.walk(), range_start);
    for child in node.children(&mut cursor) {
        let (c_start, c_end) = (child.start_byte(), child.end_byte());
        if c_end <= range_start || c_start >= range_end {
            continue;
        }
        if c_start > pos {
            push_plain(&ctx.source[pos..c_start], ctx.double_quoted, out)?;
        }
        match child.kind() {
            "expansion" => {
                let bs = ctx.source[range_start..c_start].bytes().rev().take_while(|&b| b == b'\\').count();
                if ctx.double_quoted && bs % 2 == 1 {
                    out.pop();
                    push_bounded(out, &ctx.source[c_start..c_end])?;
                } else {
                    let val = eval_var_expr(expansion_expr(child, ctx.source), ctx.primary, ctx.fallback)?;
                    push_bounded(out, &val)?;
                }
            }
            "line_continuation" => {}
            "escape_sequence" if ctx.double_quoted => {
                let text = &ctx.source[c_start..c_end];
                push_bounded(out, text.strip_prefix('\\').unwrap_or(text))?;
            }
            _ if child.child_count() > 0 => {
                collect_expanded(child, ctx, c_start.max(range_start), c_end.min(range_end), out)?;
            }
            _ => push_plain(
                &ctx.source[c_start.max(range_start)..c_end.min(range_end)],
                ctx.double_quoted,
                out,
            )?,
        }
        pos = c_end.min(range_end);
    }
    if pos < range_end {
        push_plain(&ctx.source[pos..range_end], ctx.double_quoted, out)?;
    }
    Ok(())
}

fn push_plain(segment: &str, double_quoted: bool, out: &mut String) -> Result<(), ExpandError> {
    push_bounded(out, if !double_quoted && segment == "\\ " { " " } else { segment })
}

fn expansion_expr<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    let mut cursor = node.walk();
    let range = node
        .named_children(&mut cursor)
        .find(|c| c.kind() == "variable")
        .map_or_else(|| node.byte_range(), |var| var.byte_range());
    &source[range]
}
