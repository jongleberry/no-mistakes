use super::{line_comment_and_block_bodies, LineCommentScanState};
use std::path::Path;

/// Extract host-language comment bodies with 1-based physical line numbers,
/// ignoring string literals, regex literals, and Markdown code blocks.
pub(crate) fn host_comments_for_path(source: &str, path: &Path) -> Vec<(usize, String)> {
    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    if ["md", "markdown", "mdx"]
        .iter()
        .any(|ext| extension.eq_ignore_ascii_case(ext))
    {
        return markdown_html_comments(source);
    }
    if extension.eq_ignore_ascii_case("rs") {
        let (comments, _) = super::path_inventory::rust_comments(source, true);
        return scan_lines(&comments, false);
    }
    scan_lines(source, true)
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
