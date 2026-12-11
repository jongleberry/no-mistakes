use crate::codebase::{
    analysis_session::AnalysisSession, rules::test_no_duplicate_bodies::RULE_ID,
};
use std::path::Path;
use std::sync::Arc;

pub(super) fn contains_directive(path: &Path, source: &str) -> bool {
    no_mistakes_ts_facts::extract::is_indexable(path)
        && source.contains("no-mistakes-disable-")
        && source.contains(RULE_ID)
}

pub(super) fn project(session: &AnalysisSession, path: &Path, source: &Arc<str>) -> Arc<str> {
    let comments =
        session.with_recovered_program_status(path, source, |program, text, _, panicked| {
            if panicked {
                return None;
            }
            let original = text.as_bytes();
            let mut masked = original.to_vec();
            // Preserve whitespace and byte offsets so header and line directives
            // still use the ordinary placement rules.
            for (offset, character) in text.char_indices() {
                if !character.is_whitespace() && !(offset == 0 && character == '\u{FEFF}') {
                    masked[offset..offset + character.len_utf8()].fill(b'x');
                }
            }
            let mut restore = |start: u32, end: u32| {
                let range = start as usize..end as usize;
                masked[range.clone()].copy_from_slice(&original[range]);
            };
            if let Some(hashbang) = &program.hashbang {
                restore(hashbang.span.start, hashbang.span.end);
            }
            for comment in &program.comments {
                if comment.is_line() {
                    restore(comment.span.start, comment.span.end);
                } else {
                    // Keep block framing for file headers and leave example text masked.
                    let body = comment.content_span();
                    restore(comment.span.start, body.start);
                    restore(body.end, comment.span.end);
                }
            }
            Some(String::from_utf8(masked).expect("comment projection preserves UTF-8"))
        });
    if let Ok(Some(comments)) = comments {
        return crate::text::normalize_js_line_breaks(&comments)
            .into_owned()
            .into();
    }
    let normalized = crate::text::normalize_js_line_breaks(source);
    // A fatal parse can discard the comment list. Recover only the header,
    // where neither string literals nor non-JavaScript comment prefixes apply.
    let mut rest = normalized.strip_prefix('\u{FEFF}').unwrap_or(&normalized);
    if rest.starts_with("#!") {
        rest = after_line(rest);
    }
    loop {
        rest = rest.trim_start();
        if rest.starts_with("//") {
            rest = after_line(rest);
        } else if let Some(block) = rest.strip_prefix("/*") {
            let Some((_, after)) = block.split_once("*/") else {
                break;
            };
            rest = after;
        } else {
            break;
        }
    }
    normalized[..normalized.len() - rest.len()].into()
}

fn after_line(source: &str) -> &str {
    source.split_once('\n').map_or("", |(_, after)| after)
}
