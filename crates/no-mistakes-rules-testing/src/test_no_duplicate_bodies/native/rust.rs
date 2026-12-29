use super::super::extract::{Segment, TestBody};
use super::hash_tag;
use ra_ap_rustc_lexer::{tokenize, FrontmatterAllowed, TokenKind};
use syn::spanned::Spanned;
use syn::{Attribute, FnArg, Item, ItemFn, Stmt};

pub(super) fn collect(source: &str) -> Result<Vec<TestBody>, String> {
    let parsed =
        syn::parse_file(source).map_err(|err| format!("failed to parse Rust file: {err}"))?;
    let line_starts = compute_line_starts(source);
    let mut tests = Vec::new();
    collect_items(&parsed.items, None, source, &line_starts, &mut tests);
    Ok(tests)
}

fn collect_items(
    items: &[Item],
    suite: Option<u32>,
    source: &str,
    line_starts: &[usize],
    out: &mut Vec<TestBody>,
) {
    for item in items {
        match item {
            Item::Mod(m) => {
                if let Some((_, inner)) = &m.content {
                    let mod_suite = Some(span_offset(m.mod_token.span.start(), line_starts) as u32);
                    collect_items(inner, mod_suite, source, line_starts, out);
                }
            }
            Item::Fn(func) => {
                if !is_non_parameterized_rust_test(func) {
                    continue;
                }
                let segments: Vec<Segment> = func
                    .block
                    .stmts
                    .iter()
                    .map(|stmt| rust_stmt_segment(stmt, source, line_starts))
                    .collect();
                if segments.is_empty() {
                    continue;
                }
                let start = func.sig.fn_token.span.start();
                out.push(TestBody {
                    collecting_classes: Vec::new(),
                    line: start.line,
                    column: start.column + 1,
                    title: Some(func.sig.ident.to_string()),
                    suite,
                    segments,
                    expression: false,
                });
            }
            _ => {}
        }
    }
}

fn is_non_parameterized_rust_test(func: &ItemFn) -> bool {
    let mut is_test = false;
    let mut parameterized = false;
    for attr in &func.attrs {
        let segs = attr_segments(attr);
        let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
        match refs.as_slice() {
            ["test"]
            | ["core", "prelude", "v1", "test"]
            | ["tokio", "test"]
            | ["async_std", "test"]
            | ["actix_rt", "test"] => is_test = true,
            ["rstest"] => {
                is_test = true;
                if matches!(attr.meta, syn::Meta::List(_)) {
                    parameterized = true;
                }
            }
            ["case"] | ["test_case"] | ["values"] | ["rstest", ..] => {
                parameterized = true;
            }
            _ if segs.last().is_some_and(|s| s == "test_case") => {
                parameterized = true;
            }
            _ => {}
        }
    }
    for input in &func.sig.inputs {
        if let FnArg::Typed(pat_ty) = input {
            if pat_ty.attrs.iter().any(|attr| {
                attr_segments(attr)
                    .last()
                    .is_some_and(|s| matches!(s.as_str(), "case" | "values" | "from"))
            }) {
                parameterized = true;
            }
        }
    }
    is_test && !parameterized
}

fn attr_segments(attr: &Attribute) -> Vec<String> {
    attr.path()
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect()
}

fn rust_stmt_segment(stmt: &Stmt, source: &str, line_starts: &[usize]) -> Segment {
    let span = stmt.span();
    let start = span_offset(span.start(), line_starts);
    let end = span_offset(span.end(), line_starts).min(source.len());
    let slice = source.get(start..end).unwrap_or("");
    let mut tokens = Vec::new();
    let mut syntax = Vec::new();
    let mut offset = 0usize;
    let mut last_was_semi = false;
    let mut emitted_len = 0usize;
    for tok in tokenize(slice, FrontmatterAllowed::No) {
        let len = tok.len as usize;
        let text = slice.get(offset..offset + len).unwrap_or("");
        offset += len;
        if matches!(
            tok.kind,
            TokenKind::Whitespace | TokenKind::LineComment { .. } | TokenKind::BlockComment { .. }
        ) {
            continue;
        }
        last_was_semi = tok.kind == TokenKind::Semi;
        emitted_len = tokens.len();
        syntax.push(hash_tag(std::mem::discriminant(&tok.kind)));
        let bytes = text.as_bytes();
        tokens.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        tokens.extend_from_slice(bytes);
    }
    if last_was_semi {
        tokens.truncate(emitted_len);
        syntax.pop();
    }
    Segment { tokens, syntax }
}

fn compute_line_starts(source: &str) -> Vec<usize> {
    let mut starts = vec![0];
    for (i, byte) in source.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(i + 1);
        }
    }
    starts
}

fn span_offset(loc: proc_macro2::LineColumn, line_starts: &[usize]) -> usize {
    let line_idx = loc.line.saturating_sub(1);
    let base = line_starts.get(line_idx).copied().unwrap_or(0);
    base + loc.column
}
