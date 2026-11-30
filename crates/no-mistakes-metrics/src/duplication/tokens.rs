use crate::model::LineIndex;
use cpd_core::hash::hash_token;
use cpd_core::models::{DetectionToken, Location, TokenKind, MEMBER_NAME};
use oxc_ast::ast::{JSXAttributeName, JSXElementName, Program, PropertyKey};
use oxc_ast_visit::{walk, Visit};
use oxc_parser::{Kind, Token};
use std::collections::BTreeSet;

#[derive(Debug, Clone)]
pub struct SourceToken(pub(super) DetectionToken);

impl SourceToken {
    pub fn lines(&self) -> (u32, u32) {
        (self.0.start.line, self.0.end.line)
    }
}

/// Projects tokens from the caller's OXC parse into owned detector input.
pub fn collect_tokens(program: &Program<'_>, source: &str, tokens: &[Token]) -> Vec<SourceToken> {
    let mut keys = StaticKeys::default();
    keys.visit_program(program);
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
            let fixed_name = keys.0.contains(&start)
                || index.checked_sub(1).is_some_and(|previous| {
                    matches!(tokens[previous].kind(), Kind::Dot | Kind::QuestionDot)
                });
            let (hash, name) = if kind == TokenKind::Identifier && !fixed_name {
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
