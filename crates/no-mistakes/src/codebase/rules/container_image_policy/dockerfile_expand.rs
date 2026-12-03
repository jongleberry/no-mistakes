use crate::fx::FxHashMap;
use tree_sitter::Node;

pub(super) const MAX_EXPANDED_BYTES: usize = 64 * 1024;
pub(super) const MAX_SCOPE_BYTES: usize = 256 * 1024;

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

pub(super) fn eval_var_expr<'a>(
    expr: &'a str,
    primary: &'a ArgScope,
    fallback: Option<&'a ArgScope>,
) -> Result<&'a str, ExpandError> {
    let bytes = expr.as_bytes();
    let mut name_end = 0;
    while name_end < bytes.len()
        && (bytes[name_end].is_ascii_alphanumeric() || bytes[name_end] == b'_')
        && (name_end > 0 || !bytes[name_end].is_ascii_digit())
    {
        name_end += 1;
    }
    let name = &expr[..name_end];
    let rest = &expr[name_end..];
    if name.is_empty() {
        return Err(ExpandError::Unresolved(expr.to_owned()));
    }
    if let Some(default) = rest.strip_prefix(":-") {
        return Ok(match lookup(name, primary, fallback) {
            Some(val) if !val.is_empty() => val,
            _ => default,
        });
    }
    if let Some(alt) = rest.strip_prefix(":+") {
        return Ok(match lookup(name, primary, fallback) {
            Some(val) if !val.is_empty() => alt,
            _ => "",
        });
    }
    if let Some(default) = rest.strip_prefix('-') {
        return Ok(lookup(name, primary, fallback).unwrap_or(default));
    }
    if let Some(alt) = rest.strip_prefix('+') {
        return Ok(if lookup(name, primary, fallback).is_some() {
            alt
        } else {
            ""
        });
    }
    if rest.is_empty() {
        return lookup(name, primary, fallback).ok_or_else(|| ExpandError::Unresolved(name.to_owned()));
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
    if node.kind() == "single_quoted_string" {
        let raw = &source[node.byte_range()];
        if raw.len() > MAX_EXPANDED_BYTES {
            return Err(ExpandError::BudgetExceeded);
        }
        return Ok(unescape_single(raw));
    }
    let double_quoted = node.kind() == "double_quoted_string";
    let raw = &source[node.byte_range()];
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
                let expr = expansion_expr(child, ctx.source);
                push_bounded(out, eval_var_expr(expr, ctx.primary, ctx.fallback)?)?;
            }
            "line_continuation" => {}
            "escape_sequence" if ctx.double_quoted => {
                let text = &ctx.source[c_start..c_end];
                push_bounded(out, text.strip_prefix('\\').unwrap_or(text))?;
            }
            _ if child.child_count() > 0 => {
                collect_expanded(child, ctx, c_start.max(range_start), c_end.min(range_end), out)?;
            }
            _ => push_plain(&ctx.source[c_start..c_end], ctx.double_quoted, out)?,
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
    if let Some(var) = node.named_children(&mut cursor).find(|c| c.kind() == "variable") {
        return &source[var.byte_range()];
    }
    let raw = &source[node.byte_range()];
    raw.strip_prefix("${")
        .and_then(|s| s.strip_suffix('}'))
        .or_else(|| raw.strip_prefix('$'))
        .unwrap_or(raw)
}

pub(super) fn unescape_single(raw: &str) -> String {
    let inner = raw
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .unwrap_or(raw);
    inner.replace("\\'", "'").replace("\\\\", "\\")
}
