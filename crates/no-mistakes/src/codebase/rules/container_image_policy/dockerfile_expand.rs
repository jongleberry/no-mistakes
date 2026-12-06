use super::dockerfile_param::{expand_word_depth, matching_brace, split_param_registry_port, strip_line_continuations, unescape_single};
use crate::fx::FxHashMap;
use tree_sitter::Node;

pub(super) const MAX_EXPANDED_BYTES: usize = 64 * 1024;
pub(super) const MAX_SCOPE_BYTES: usize = 256 * 1024;
const MAX_VAR_DEPTH: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ArgValue {
    Known(String),
    Unset,
    Unresolved(String),
}

impl ArgValue {
    pub(super) fn byte_len(&self) -> usize {
        match self {
            Self::Known(s) | Self::Unresolved(s) => s.len(),
            Self::Unset => 0,
        }
    }
}

pub(super) type ArgScope = FxHashMap<String, ArgValue>;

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
    let val = match lookup(name, primary, fallback) {
        Some(ArgValue::Unresolved(u)) => return Err(ExpandError::Unresolved(u.clone())),
        Some(ArgValue::Known(v)) => Some(v.as_str()),
        Some(ArgValue::Unset) | None => None,
    };
    let expand = |w| expand_word_depth(w, false, primary, fallback, depth + 1);
    if let Some(d) = rest.strip_prefix(":-") {
        return val.filter(|v| !v.is_empty()).map_or_else(|| expand(d), |v| Ok(v.to_owned()));
    }
    if let Some(a) = rest.strip_prefix(":+") {
        return val.filter(|v| !v.is_empty()).map_or_else(|| Ok(String::new()), |_| expand(a));
    }
    if let Some(d) = rest.strip_prefix('-') {
        return val.map_or_else(|| expand(d), |v| Ok(v.to_owned()));
    }
    if let Some(a) = rest.strip_prefix('+') {
        return val.map_or_else(|| Ok(String::new()), |_| expand(a));
    }
    if rest.is_empty() {
        return val.map(str::to_owned).ok_or_else(|| ExpandError::Unresolved(name.to_owned()));
    }
    Err(ExpandError::Unresolved(expr.to_owned()))
}

fn lookup<'a>(name: &str, primary: &'a ArgScope, fallback: Option<&'a ArgScope>) -> Option<&'a ArgValue> {
    primary.get(name).or_else(|| fallback.and_then(|scope| scope.get(name)))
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
    if node.kind() == "image_spec" && raw.contains(['\'', '"']) {
        let raw = strip_line_continuations(raw);
        return expand_word_depth(&raw, false, primary, fallback, 0);
    }
    if node.kind() == "single_quoted_string" {
        if raw.len() > MAX_EXPANDED_BYTES {
            return Err(ExpandError::BudgetExceeded);
        }
        return Ok(unescape_single(raw));
    }
    let double_quoted = node.kind() == "double_quoted_string";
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
    let (mut cursor, mut pos, in_image) = (node.walk(), range_start, node.kind() == "image_name");
    for child in node.children(&mut cursor) {
        let (c_start, c_end) = (child.start_byte(), child.end_byte());
        if c_end <= range_start || c_start >= range_end {
            continue;
        }
        if c_start > pos {
            push_segment(&ctx.source[pos..c_start], in_image, ctx, out)?;
        }
        match child.kind() {
            "expansion" => {
                let bs = ctx.source[range_start..c_start].bytes().rev().take_while(|&b| b == b'\\').count();
                if ctx.double_quoted && bs % 2 == 1 {
                    out.pop();
                    push_bounded(out, &ctx.source[c_start..c_end])?;
                } else {
                    expand_expr_token(&ctx.source[c_start..c_end], ctx, out)?;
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
            _ => push_segment(&ctx.source[c_start.max(range_start)..c_end.min(range_end)], in_image || child.kind() == "image_name", ctx, out)?,
        }
        pos = c_end.min(range_end);
    }
    if pos < range_end {
        push_segment(&ctx.source[pos..range_end], in_image, ctx, out)?;
    }
    Ok(())
}

fn push_segment(seg: &str, in_image: bool, ctx: &ExpandCtx<'_>, out: &mut String) -> Result<(), ExpandError> {
    if in_image {
        if let Some((pre, expr, rest)) = split_param_registry_port(seg) {
            push_bounded(out, pre)?;
            expand_expr_token(expr, ctx, out)?;
            return push_bounded(out, rest);
        }
    }
    push_bounded(out, if !ctx.double_quoted && seg == "\\ " { " " } else { seg })
}

fn expand_expr_token(token: &str, ctx: &ExpandCtx<'_>, out: &mut String) -> Result<(), ExpandError> {
    let raw = strip_line_continuations(token);
    if raw.strip_prefix("${").is_some_and(|inner| {
        inner.contains("${") || matching_brace(inner.as_bytes()).is_none_or(|close| close + 1 != inner.len())
    }) {
        return Err(ExpandError::Unresolved(raw.into_owned()));
    }
    let body = raw.strip_prefix('$').unwrap_or(&raw);
    let expr = body.strip_prefix('{').and_then(|s| s.strip_suffix('}')).unwrap_or(body);
    push_bounded(out, &eval_var_expr(expr, ctx.primary, ctx.fallback)?)
}
