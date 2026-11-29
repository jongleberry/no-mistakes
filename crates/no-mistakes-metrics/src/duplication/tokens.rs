use crate::model::LineIndex;
use cpd_core::hash::hash_token;
use cpd_core::models::{DetectionToken, Location, TokenKind, MEMBER_NAME};
use oxc_parser::{Kind, Token};

#[derive(Debug, Clone)]
pub struct SourceToken(pub(super) DetectionToken);

impl SourceToken {
    pub fn lines(&self) -> (u32, u32) {
        (self.0.start.line, self.0.end.line)
    }
}

/// Projects tokens from the caller's OXC parse into owned detector input.
pub fn collect_tokens(source: &str, tokens: &[Token]) -> Vec<SourceToken> {
    let lines = LineIndex::new(source);
    tokens
        .iter()
        .enumerate()
        .filter_map(|(index, token)| {
            let start = token.start();
            let end = token.end();
            if start >= end || matches!(token.kind(), Kind::Eof | Kind::Undetermined | Kind::Skip) {
                return None;
            }
            let text = source.get(start as usize..end as usize)?;
            let kind = classify(token.kind());
            let raw_hash = hash_token(kind.discriminant(), text, false);
            let member = index.checked_sub(1).is_some_and(|previous| {
                matches!(tokens[previous].kind(), Kind::Dot | Kind::QuestionDot)
            });
            let (hash, name) = if kind == TokenKind::Identifier && !member {
                (
                    hash_token(kind.discriminant(), "$id", false),
                    (raw_hash & !MEMBER_NAME).max(1),
                )
            } else {
                (raw_hash, 0)
            };
            let start_line = lines.line_of(start);
            let end_line = lines.end_line_of(start, end);
            Some(SourceToken(DetectionToken {
                hash,
                raw_hash,
                name,
                start: Location::new(start_line, 0, start),
                end: Location::new(end_line, 0, end),
                range: [start as usize, end as usize],
            }))
        })
        .collect()
}

fn classify(kind: Kind) -> TokenKind {
    if kind == Kind::Ident {
        TokenKind::Identifier
    } else if kind.is_any_keyword() {
        TokenKind::Keyword
    } else if kind.is_literal() {
        TokenKind::Literal
    } else {
        TokenKind::Other
    }
}
