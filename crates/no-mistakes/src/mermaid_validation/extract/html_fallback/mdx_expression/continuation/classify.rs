use super::LeadingContinuation;
use crate::ast::{parse, with_token_demand, Token, TokenKind};
use oxc_allocator::Allocator;
use oxc_ast::ast::Comment;
use oxc_span::SourceType;
use std::path::Path;

const CONTINUATION_PREFIX: &str = "x ";
const SENTINEL_PATH: &str = "mdx-continuation.mjs";

pub(super) fn classify_continuation_source(
    source: &[u8],
    unclosed_comment: LeadingContinuation,
) -> LeadingContinuation {
    let text = String::from_utf8_lossy(source);
    let prefixed = format!("{CONTINUATION_PREFIX}{text}");
    with_parsed(&prefixed, |tokens, comments, src| {
        if let Some(token) = tokens.get(1) {
            return classify_token(token, src);
        }
        let tail = trailing_after_leading_comments(src, comments);
        if tail.is_empty() {
            LeadingContinuation::Defer
        } else if tail.starts_with("/*") {
            unclosed_comment
        } else if tail.starts_with("```") {
            LeadingContinuation::End
        } else if tail.starts_with('`') {
            LeadingContinuation::Continue
        } else {
            classify_fatal_tail(tail)
        }
    })
}

fn with_parsed<T>(source: &str, f: impl FnOnce(&[Token], &[Comment], &str) -> T) -> T {
    let allocator = Allocator::default();
    let sentinel = Path::new(SENTINEL_PATH);
    let parsed = with_token_demand(sentinel, true, || {
        parse(sentinel, &allocator, source, SourceType::mjs())
    });
    f(&parsed.tokens, &parsed.program.comments, source)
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

fn classify_fatal_tail(tail: &str) -> LeadingContinuation {
    if tail.starts_with('(') {
        return probe_token("x ()", 1).unwrap_or(LeadingContinuation::End);
    }
    if tail.starts_with('[') {
        return probe_token("x [y]", 1).unwrap_or(LeadingContinuation::End);
    }
    if let Some(word) = leading_identifier(tail) {
        return probe_token(&format!("x {word} y"), 1)
            .or_else(|| probe_token(&format!("class A {word} B {{}}"), 2))
            .unwrap_or(LeadingContinuation::End);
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
    with_parsed(source, |tokens, _, src| {
        tokens
            .get(token_index)
            .map(|token| classify_token(token, src))
    })
}

fn classify_token(token: &Token, prefixed: &str) -> LeadingContinuation {
    match token.kind() {
        TokenKind::NoSubstitutionTemplate | TokenKind::TemplateHead => {
            if prefixed[token.start() as usize..].starts_with("```") {
                LeadingContinuation::End
            } else {
                LeadingContinuation::Continue
            }
        }
        TokenKind::Dot
        | TokenKind::QuestionDot
        | TokenKind::LParen
        | TokenKind::LBrack
        | TokenKind::Question
        | TokenKind::Question2
        | TokenKind::Question2Eq
        | TokenKind::Comma
        | TokenKind::Plus
        | TokenKind::PlusEq
        | TokenKind::Minus
        | TokenKind::MinusEq
        | TokenKind::Star
        | TokenKind::StarEq
        | TokenKind::Star2
        | TokenKind::Star2Eq
        | TokenKind::Slash
        | TokenKind::SlashEq
        | TokenKind::Percent
        | TokenKind::PercentEq
        | TokenKind::Amp
        | TokenKind::Amp2
        | TokenKind::AmpEq
        | TokenKind::Amp2Eq
        | TokenKind::Pipe
        | TokenKind::Pipe2
        | TokenKind::PipeEq
        | TokenKind::Pipe2Eq
        | TokenKind::Caret
        | TokenKind::CaretEq
        | TokenKind::LAngle
        | TokenKind::LtEq
        | TokenKind::ShiftLeft
        | TokenKind::ShiftLeftEq
        | TokenKind::RAngle
        | TokenKind::GtEq
        | TokenKind::ShiftRight
        | TokenKind::ShiftRightEq
        | TokenKind::ShiftRight3
        | TokenKind::ShiftRight3Eq
        | TokenKind::Eq
        | TokenKind::Eq2
        | TokenKind::Eq3
        | TokenKind::Neq
        | TokenKind::Neq2
        | TokenKind::In
        | TokenKind::Instanceof
        | TokenKind::Extends => LeadingContinuation::Continue,
        _ => LeadingContinuation::End,
    }
}
