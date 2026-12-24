use super::Region;
use pulldown_cmark::{Event, Options, Parser};
use std::ops::Range;

pub(super) fn regions(source: &str) -> Vec<Region> {
    comments(source).into_iter().map(Region::Comment).collect()
}

/// HTML comments outside fenced, indented and inline code, even inside lists and
/// block quotes. The code is an example, not a live comment.
pub(in super::super) fn comments(source: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for (event, range) in Parser::new_ext(source, Options::all()).into_offset_iter() {
        if !matches!(event, Event::Html(_) | Event::InlineHtml(_)) {
            continue;
        }
        let html = &source[range.clone()];
        let mut cursor = 0;
        while let Some(start) = html[cursor..].find("<!--") {
            let start = cursor + start;
            let end = html[start..]
                .find("-->")
                .map_or(html.len(), |end| start + end + 3);
            found.push(range.start + start..range.start + end);
            cursor = end;
        }
    }
    found
}
