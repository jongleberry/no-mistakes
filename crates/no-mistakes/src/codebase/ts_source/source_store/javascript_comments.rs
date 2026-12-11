use super::SourceStore;
use crate::codebase::{
    analysis_session::AnalysisSession, rules::test_no_duplicate_bodies::RULE_ID,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn contains_directive(path: &Path, source: &str) -> bool {
    no_mistakes_ts_facts::extract::is_indexable(path)
        && source.contains("no-mistakes-disable-")
        && source.contains(RULE_ID)
}

pub(super) fn project(session: &AnalysisSession, path: &Path, source: &Arc<str>) -> Arc<str> {
    session
        .with_recovered_program_status(path, source, |program, text, _, panicked| {
            project_parsed(text, (!panicked).then_some(program))
        })
        .unwrap_or_else(|_| project_parsed(source, None))
}

pub(super) fn project_parsed(
    source: &str,
    program: Option<&oxc_ast::ast::Program<'_>>,
) -> Arc<str> {
    let Some(program) = program else {
        return project_header(source);
    };
    let original = source.as_bytes();
    let mut masked = original.to_vec();
    // Preserve whitespace and byte offsets so header and line directives
    // still use the ordinary placement rules.
    for (offset, character) in source.char_indices() {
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
    let masked = String::from_utf8(masked).expect("comment projection preserves UTF-8");
    crate::text::normalize_js_line_breaks(&masked)
        .into_owned()
        .into()
}

fn project_header(source: &str) -> Arc<str> {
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

impl SourceStore {
    pub(crate) fn prepare_audit_duplicate_body_suppressions<'a>(
        &self,
        paths: impl IntoIterator<Item = &'a PathBuf>,
        session: Option<&AnalysisSession>,
    ) {
        use rayon::prelude::*;
        let paths: Vec<_> = paths.into_iter().collect();
        let with_directives: Vec<_> = paths
            .into_par_iter()
            .filter(|path| no_mistakes_ts_facts::extract::is_indexable(path))
            .filter_map(|path| {
                let comments = self.suppressions_for_path(path)?;
                comments.has_javascript_directive().then_some(comments)
            })
            .collect();
        // Audit-only sources may still have a cached program on the preparing thread.
        for comments in with_directives {
            comments.javascript(session);
        }
    }
}
