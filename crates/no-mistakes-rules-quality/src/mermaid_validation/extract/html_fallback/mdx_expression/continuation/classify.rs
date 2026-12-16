use super::LeadingContinuation;
use no_mistakes_ts_facts::ast::{parse, with_token_demand, Token};
use oxc_allocator::Allocator;
use oxc_ast::ast::Comment;
use oxc_diagnostics::OxcDiagnostic;
use oxc_span::SourceType;
use std::path::Path;

#[path = "tokens.rs"]
mod tokens;
use tokens::classify_token;

const CONTINUATION_PREFIX: &str = "x ";
const SENTINEL_PATH: &str = "mdx-continuation.mjs";

pub(super) fn classify_continuation_source(
    source: &[u8],
    unclosed_comment: LeadingContinuation,
    pending_conditional: bool,
) -> LeadingContinuation {
    let text = String::from_utf8_lossy(source);
    let prefixed = format!("{CONTINUATION_PREFIX}{text}");
    with_parsed(&prefixed, |tokens, comments, diagnostics, src| {
        if let Some(token) = tokens.get(1) {
            return classify_token(token, src, pending_conditional);
        }
        let tail = trailing_after_leading_comments(src, comments);
        if tail.is_empty() {
            LeadingContinuation::Defer
        } else if tail.starts_with("/*") {
            unclosed_comment
        } else if tail.starts_with("```") {
            LeadingContinuation::End
        } else if tail.starts_with('`') || (pending_conditional && tail.starts_with(':')) {
            LeadingContinuation::Continue
        } else {
            classify_fatal_tail(tail, is_valid_multiline_prefix(src, diagnostics))
        }
    })
}

fn with_parsed<T>(
    source: &str,
    f: impl FnOnce(&[Token], &[Comment], &[OxcDiagnostic], &str) -> T,
) -> T {
    let allocator = Allocator::default();
    let sentinel = Path::new(SENTINEL_PATH);
    let parsed = with_token_demand(sentinel, true, || {
        parse(
            sentinel,
            &allocator,
            source,
            SourceType::mjs().with_jsx(true),
        )
    });
    f(
        &parsed.tokens,
        &parsed.program.comments,
        &parsed.diagnostics,
        source,
    )
}

fn trailing_after_leading_comments<'a>(prefixed: &'a str, comments: &[Comment]) -> &'a str {
    let mut cursor = CONTINUATION_PREFIX.len();
    for comment in comments {
        let start = comment.span.start as usize;
        if !prefixed[cursor..start]
            .chars()
            .all(|ch| ch.is_whitespace() || ch == '\u{feff}')
        {
            break;
        }
        cursor = (comment.span.end as usize).min(prefixed.len());
    }
    prefixed[cursor..].trim_start_matches(|ch: char| ch.is_whitespace() || ch == '\u{feff}')
}

fn is_valid_multiline_prefix(source: &str, diagnostics: &[OxcDiagnostic]) -> bool {
    let Some(first_offset) = diagnostics
        .iter()
        .map(|diagnostic| {
            diagnostic
                .labels
                .first()
                .map_or(0, |label| label.offset() as usize)
        })
        .min()
    else {
        return true;
    };
    let rest = source.get(first_offset..).unwrap_or("");
    rest.is_empty()
        || (rest.starts_with('`') && !rest.starts_with("```"))
        || rest.starts_with("/*")
        || ((rest.starts_with('\'') || rest.starts_with('"'))
            && source.trim_end_matches(['\r', '\n']).ends_with('\\'))
}

fn classify_fatal_tail(tail: &str, valid_expr_prefix: bool) -> LeadingContinuation {
    if let Some(word) = leading_identifier(tail) {
        if valid_expr_prefix {
            if let Some(result) = probe_token(&format!("x {word} y"), 1) {
                return result;
            }
        }
        if matches!(
            probe_token(&format!("class A {word} B {{}}"), 2),
            Some(LeadingContinuation::Continue)
        ) {
            let valid_extends = with_parsed(&format!("class A {tail}"), |tokens, _, diags, src| {
                tokens.get(2).is_some() || is_valid_multiline_prefix(src, diags)
            });
            return if valid_extends {
                LeadingContinuation::Continue
            } else {
                LeadingContinuation::End
            };
        }
        return LeadingContinuation::End;
    }
    if !valid_expr_prefix {
        return LeadingContinuation::End;
    }
    if tail.starts_with('(') {
        return probe_token("x ()", 1).unwrap_or(LeadingContinuation::End);
    }
    if tail.starts_with('[') {
        return probe_token("x [y]", 1).unwrap_or(LeadingContinuation::End);
    }
    if let Some(op) = leading_operator(tail) {
        let probe = if op.starts_with('?') && !op.starts_with("?.") && !op.starts_with("??") {
            format!("x {op} y : z")
        } else {
            format!("x {op} y")
        };
        return probe_token(&probe, 1).unwrap_or(LeadingContinuation::End);
    }
    LeadingContinuation::End
}

fn leading_identifier(tail: &str) -> Option<&str> {
    let mut chars = tail.char_indices();
    let (_, first) = chars.next()?;
    if !(unicode_id_start::is_id_start(first) || matches!(first, '_' | '$')) {
        return None;
    }
    let mut end = first.len_utf8();
    for (idx, ch) in chars {
        if !(unicode_id_start::is_id_continue(ch) || matches!(ch, '$' | '\u{200c}' | '\u{200d}')) {
            break;
        }
        end = idx + ch.len_utf8();
    }
    Some(&tail[..end])
}

fn leading_operator(tail: &str) -> Option<&str> {
    let bytes = tail.as_bytes();
    let mut end = 0;
    while end < bytes.len().min(4) {
        if bytes[end..].starts_with(b"//") || bytes[end..].starts_with(b"/*") {
            break;
        }
        if !b".?+-*/%&|^<>=!,".contains(&bytes[end]) {
            break;
        }
        end += 1;
    }
    (end > 0).then(|| &tail[..end])
}

fn probe_token(source: &str, token_index: usize) -> Option<LeadingContinuation> {
    with_parsed(source, |tokens, _, _, src| {
        tokens
            .get(token_index)
            .map(|token| classify_token(token, src, false))
    })
}
