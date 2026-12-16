use crate::model::LineIndex;
use cpd_core::hash::hash_token;
use cpd_core::models::{DetectionToken, Location, TokenKind, MEMBER_NAME};
use oxc_ast::ast::{JSXAttributeName, JSXElementName, Program, PropertyKey};
use oxc_ast_visit::{walk, Visit};
use oxc_parser::{Kind, Token};
use std::collections::BTreeSet;

#[derive(Debug, Clone)]
pub struct SourceToken {
    pub(super) token: DetectionToken,
    pub(super) boundary: bool,
}

impl SourceToken {
    pub fn lines(&self) -> (u32, u32) {
        (self.token.start.line, self.token.end.line)
    }
}

/// Language-independent token classification shared by all duplication tokenizers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicationTokenKind {
    Identifier,
    Keyword,
    Literal,
    Other,
}

/// Encodes source tokens with consistent identifier-renaming normalization and line spans.
pub struct TokenEncoder {
    lines: LineIndex,
}

impl TokenEncoder {
    pub fn new(source: &str) -> Self {
        Self {
            lines: LineIndex::new(source),
        }
    }

    /// Split the detector input without joining code on either side of a skipped item.
    pub fn boundary(&self, start: u32, end: u32) -> SourceToken {
        let mut marker = self.encode(DuplicationTokenKind::Other, "", start, end, false);
        marker.boundary = true;
        marker
    }

    pub fn encode(
        &self,
        kind: DuplicationTokenKind,
        text: &str,
        start: u32,
        end: u32,
        fixed_name: bool,
    ) -> SourceToken {
        let cpd_kind = match kind {
            DuplicationTokenKind::Identifier => TokenKind::Identifier,
            DuplicationTokenKind::Keyword => TokenKind::Keyword,
            DuplicationTokenKind::Literal => TokenKind::Literal,
            DuplicationTokenKind::Other => TokenKind::Other,
        };
        let raw_hash = hash_token(cpd_kind.discriminant(), text, false);
        let (hash, name) = if cpd_kind == TokenKind::Identifier && !fixed_name {
            (
                hash_token(cpd_kind.discriminant(), "$id", false),
                (raw_hash & !MEMBER_NAME).max(1),
            )
        } else {
            (raw_hash, 0)
        };
        let start_line = self.lines.line_of(start);
        let end_line = self.lines.end_line_of(start, end);
        SourceToken {
            token: DetectionToken {
                hash,
                raw_hash,
                name,
                start: Location::new(start_line, 0, start),
                end: Location::new(end_line, 0, end),
                range: [start as usize, end as usize],
            },
            boundary: false,
        }
    }
}

/// Projects tokens from the caller's OXC parse into owned detector input.
pub fn collect_tokens(program: &Program<'_>, source: &str, tokens: &[Token]) -> Vec<SourceToken> {
    let mut keys = StaticKeys::default();
    keys.visit_program(program);
    let encoder = TokenEncoder::new(source);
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
            let fixed_name = keys.0.contains(&start)
                || index.checked_sub(1).is_some_and(|previous| {
                    matches!(tokens[previous].kind(), Kind::Dot | Kind::QuestionDot)
                });
            Some(encoder.encode(kind, text, start, end, fixed_name))
        })
        .collect()
}

fn classify(kind: Kind) -> DuplicationTokenKind {
    if kind == Kind::Ident {
        DuplicationTokenKind::Identifier
    } else if kind.is_any_keyword() {
        DuplicationTokenKind::Keyword
    } else if kind.is_literal() {
        DuplicationTokenKind::Literal
    } else {
        DuplicationTokenKind::Other
    }
}

#[derive(Default)]
struct StaticKeys(BTreeSet<u32>);

impl<'a> Visit<'a> for StaticKeys {
    fn visit_jsx_element_name(&mut self, name: &JSXElementName<'a>) {
        match name {
            JSXElementName::Identifier(identifier) => {
                self.0.insert(identifier.span.start);
            }
            JSXElementName::NamespacedName(name) => {
                self.0.insert(name.namespace.span.start);
                self.0.insert(name.name.span.start);
            }
            _ => {}
        }
    }

    fn visit_jsx_attribute_name(&mut self, name: &JSXAttributeName<'a>) {
        match name {
            JSXAttributeName::Identifier(identifier) => {
                self.0.insert(identifier.span.start);
            }
            JSXAttributeName::NamespacedName(name) => {
                self.0.insert(name.namespace.span.start);
                self.0.insert(name.name.span.start);
            }
        }
    }

    fn visit_property_key(&mut self, key: &PropertyKey<'a>) {
        if let PropertyKey::StaticIdentifier(identifier) = key {
            self.0.insert(identifier.span.start);
        }
        walk::walk_property_key(self, key);
    }
}
