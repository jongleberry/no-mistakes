use super::{line_comment_and_block_bodies, LineCommentScanState};
use std::path::Path;
use std::sync::Arc;

/// Extract host-language comment bodies with 1-based physical starting line numbers,
/// using dedicated parsers for JS/TS (`oxc`), Markdown (`pulldown_cmark`), and Rust
/// (`ra_ap_rustc_lexer`), and `comment_parser` for other host languages.
pub(crate) fn host_comments_for_path(source: &str, path: &Path) -> Vec<(usize, String)> {
    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    if ["md", "markdown", "mdx"]
        .iter()
        .any(|ext| extension.eq_ignore_ascii_case(ext))
    {
        return markdown_html_comments(source);
    }
    if extension.eq_ignore_ascii_case("rs") {
        return rust_lexer_comments(source);
    }
    if no_mistakes_ts_facts::extract::is_indexable(path) {
        if let Some(comments) = ts_ast_comments(source, path) {
            return comments;
        }
    }
    scan_lines(source, extension, true)
}

fn ts_ast_comments(source: &str, path: &Path) -> Option<Vec<(usize, String)>> {
    let starts: Vec<usize> = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(idx, _)| idx + 1))
        .collect();
    no_mistakes_ts_facts::ast::with_recovered_typescript_program_observed(
        path,
        Arc::from(source),
        || {},
        |program, src, _| {
            program
                .comments
                .iter()
                .filter_map(|comment| {
                    let span = comment.content_span();
                    let raw = src.get(span.start as usize..span.end as usize)?;
                    let line = starts.partition_point(|start| *start <= span.start as usize);
                    Some((line, raw.to_string()))
                })
                .collect()
        },
    )
    .ok()
}

fn rust_lexer_comments(source: &str) -> Vec<(usize, String)> {
    use ra_ap_rustc_lexer::{tokenize, FrontmatterAllowed, TokenKind};
    let mut out = Vec::new();
    let mut offset = 0usize;
    let mut line = 1usize;
    for token in tokenize(source, FrontmatterAllowed::No) {
        let len = token.len as usize;
        let text = &source[offset..offset + len];
        match token.kind {
            TokenKind::LineComment { .. } => {
                out.push((line, text.trim_start_matches("//").to_string()));
            }
            TokenKind::BlockComment { terminated, .. } => {
                let inner = text.strip_prefix("/*").unwrap_or(text);
                let inner = if terminated {
                    inner.strip_suffix("*/").unwrap_or(inner)
                } else {
                    inner
                };
                out.push((line, inner.to_string()));
            }
            _ => {}
        }
        line += text.bytes().filter(|byte| *byte == b'\n').count();
        offset += len;
    }
    out
}

fn scan_lines(source: &str, extension: &str, track_quotes: bool) -> Vec<(usize, String)> {
    let hash_comments_anywhere = ["py", "pyi", "rb", "toml"]
        .iter()
        .any(|ext| extension.eq_ignore_ascii_case(ext));
    let html_comments_anywhere = ["html", "htm", "xml", "svg", "vue", "svelte", "astro"]
        .iter()
        .any(|ext| extension.eq_ignore_ascii_case(ext));
    let xml_markup = ["xml", "svg"]
        .iter()
        .any(|ext| extension.eq_ignore_ascii_case(ext));
    let mut state = LineCommentScanState {
        track_quotes,
        hash_comments_anywhere,
        html_comments_anywhere,
        xml_markup,
        ..Default::default()
    };
    let mut out = Vec::new();
    let mut pending: Option<(usize, String)> = None;
    for (index, line) in source.trim_start_matches('\u{FEFF}').lines().enumerate() {
        let line_no = index + 1;
        let was_multi = state.in_block_comment || state.in_html_comment;
        let bodies = line_comment_and_block_bodies(line, &mut state);
        let still_multi = state.in_block_comment || state.in_html_comment;
        let len = bodies.len();
        for (i, body) in bodies.into_iter().enumerate() {
            if was_multi && i == 0 {
                if let Some((_, ref mut buf)) = pending {
                    buf.push('\n');
                    buf.push_str(body);
                }
                if i + 1 < len || !still_multi {
                    if let Some(finished) = pending.take() {
                        out.push(finished);
                    }
                }
            } else if still_multi && i + 1 == len {
                pending = Some((line_no, body.to_string()));
            } else {
                out.push((line_no, body.to_string()));
            }
        }
    }
    if let Some(finished) = pending {
        out.push(finished);
    }
    out
}

fn markdown_html_comments(source: &str) -> Vec<(usize, String)> {
    use pulldown_cmark::{Event, Options, Parser};
    let starts: Vec<usize> = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(idx, _)| idx + 1))
        .collect();
    let mut out = Vec::new();
    for (event, range) in Parser::new_ext(source, Options::all()).into_offset_iter() {
        if !matches!(event, Event::Html(_) | Event::InlineHtml(_)) {
            continue;
        }
        let html = &source[range.clone()];
        let mut cursor = 0;
        while let Some(rel_start) = html[cursor..].find("<!--") {
            let start = cursor + rel_start;
            let body_start = start + 4;
            let body_end = html[body_start..]
                .find("-->")
                .map_or(html.len(), |end| body_start + end);
            let start_line = starts.partition_point(|pos| *pos <= range.start + body_start);
            out.push((start_line, html[body_start..body_end].to_string()));
            cursor = (body_end + 3).min(html.len());
        }
    }
    out
}
