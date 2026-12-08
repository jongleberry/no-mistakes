use super::{line_comment_and_block_bodies, LineCommentScanState};
use std::path::Path;

/// Extract host-language comment bodies with 1-based physical line numbers,
/// using dedicated parsers for Markdown (`pulldown_cmark`) and Rust
/// (`ra_ap_rustc_lexer`) and `comment_parser` for other host languages.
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
    scan_lines(source, true)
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
                for (delta, segment) in inner.lines().enumerate() {
                    out.push((line + delta, segment.to_string()));
                }
            }
            _ => {}
        }
        line += text.bytes().filter(|byte| *byte == b'\n').count();
        offset += len;
    }
    out
}

fn scan_lines(source: &str, track_quotes: bool) -> Vec<(usize, String)> {
    let mut state = LineCommentScanState {
        track_quotes,
        ..Default::default()
    };
    let mut out = Vec::new();
    for (index, line) in source.trim_start_matches('\u{FEFF}').lines().enumerate() {
        let line_no = index + 1;
        for body in line_comment_and_block_bodies(line, &mut state) {
            out.push((line_no, body.to_string()));
        }
    }
    out
}

fn markdown_html_comments(source: &str) -> Vec<(usize, String)> {
    use pulldown_cmark::{Event, Options, Parser};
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
            let start_line = source[..range.start + body_start]
                .bytes()
                .filter(|byte| *byte == b'\n')
                .count()
                + 1;
            for (offset, segment) in html[body_start..body_end].lines().enumerate() {
                out.push((start_line + offset, segment.to_string()));
            }
            cursor = (body_end + 3).min(html.len());
        }
    }
    out
}
