use crate::fx::FxHashMap;
use tree_sitter::Node;

pub(super) type ArgScope = FxHashMap<String, Option<String>>;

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
) -> Result<String, String> {
    if let Some((name, default)) = expr.split_once(":-") {
        return Ok(match lookup(name, primary, fallback) {
            Some(val) if !val.is_empty() => val.to_owned(),
            _ => default.to_owned(),
        });
    }
    if let Some((name, alt)) = expr.split_once(":+") {
        return Ok(match lookup(name, primary, fallback) {
            Some(val) if !val.is_empty() => alt.to_owned(),
            _ => String::new(),
        });
    }
    if let Some((name, default)) = expr.split_once('-') {
        return Ok(lookup(name, primary, fallback).unwrap_or(default).to_owned());
    }
    if let Some((name, alt)) = expr.split_once('+') {
        return Ok(if lookup(name, primary, fallback).is_some() {
            alt.to_owned()
        } else {
            String::new()
        });
    }
    lookup(expr, primary, fallback)
        .map(str::to_owned)
        .ok_or_else(|| expr.to_owned())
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

pub(super) fn expand_ast_node(
    node: Node<'_>,
    source: &str,
    primary: &ArgScope,
    fallback: Option<&ArgScope>,
) -> Result<String, String> {
    if node.kind() == "single_quoted_string" {
        let raw = &source[node.byte_range()];
        let inner = raw
            .strip_prefix('\'')
            .and_then(|s| s.strip_suffix('\''))
            .unwrap_or(raw);
        return Ok(inner.replace("\\'", "'").replace("\\\\", "\\"));
    }
    let double_quoted = node.kind() == "double_quoted_string";
    let raw = &source[node.byte_range()];
    let start = node.start_byte() + usize::from(double_quoted && raw.starts_with('"'));
    let end = node.end_byte() - usize::from(double_quoted && raw.ends_with('"') && raw.len() >= 2);
    let ctx = ExpandCtx {
        source,
        double_quoted,
        primary,
        fallback,
    };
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
) -> Result<(), String> {
    let mut cursor = node.walk();
    let mut pos = range_start;
    for child in node.children(&mut cursor) {
        let (c_start, c_end) = (child.start_byte(), child.end_byte());
        if c_end <= range_start || c_start >= range_end {
            continue;
        }
        if c_start > pos {
            push_plain(&ctx.source[pos..c_start], ctx.double_quoted, out);
        }
        match child.kind() {
            "expansion" => {
                let expr = expansion_expr(child, ctx.source);
                out.push_str(&eval_var_expr(expr, ctx.primary, ctx.fallback)?);
            }
            "line_continuation" => {}
            "escape_sequence" if ctx.double_quoted => {
                let text = &ctx.source[c_start..c_end];
                out.push_str(text.strip_prefix('\\').unwrap_or(text));
            }
            _ if child.child_count() > 0 => {
                collect_expanded(
                    child,
                    ctx,
                    c_start.max(range_start),
                    c_end.min(range_end),
                    out,
                )?;
            }
            _ => push_plain(&ctx.source[c_start..c_end], ctx.double_quoted, out),
        }
        pos = c_end.min(range_end);
    }
    if pos < range_end {
        push_plain(&ctx.source[pos..range_end], ctx.double_quoted, out);
    }
    Ok(())
}

fn push_plain(segment: &str, double_quoted: bool, out: &mut String) {
    out.push_str(if !double_quoted && segment == "\\ " {
        " "
    } else {
        segment
    });
}

fn expansion_expr<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    let mut cursor = node.walk();
    if let Some(var) = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == "variable")
    {
        return &source[var.byte_range()];
    }
    let raw = &source[node.byte_range()];
    raw.strip_prefix("${")
        .and_then(|s| s.strip_suffix('}'))
        .or_else(|| raw.strip_prefix('$'))
        .unwrap_or(raw)
}

pub(super) fn expand_param_value(
    raw: &str,
    primary: &ArgScope,
    fallback: Option<&ArgScope>,
) -> Result<String, String> {
    if !raw.contains('$') {
        return Ok(raw.to_owned());
    }
    let (mut out, bytes, mut index) = (String::with_capacity(raw.len()), raw.as_bytes(), 0);
    while index < bytes.len() {
        if bytes[index] != b'$' {
            let ch = raw[index..].chars().next().unwrap_or_default();
            out.push(ch);
            index += ch.len_utf8();
            continue;
        }
        if bytes.get(index + 1) == Some(&b'{') {
            let Some(close) = raw[index + 2..].find('}') else {
                return Err(raw[index..].to_owned());
            };
            out.push_str(&eval_var_expr(&raw[index + 2..index + 2 + close], primary, fallback)?);
            index += close + 3;
            continue;
        }
        let start = index + 1;
        let mut end = start;
        while end < bytes.len()
            && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
            && (end > start || !bytes[end].is_ascii_digit())
        {
            end += 1;
        }
        if end == start {
            out.push('$');
            index += 1;
        } else {
            out.push_str(&eval_var_expr(&raw[start..end], primary, fallback)?);
            index = end;
        }
    }
    Ok(out)
}
