use crate::model::LineIndex;
use cpd_core::hash::hash_token;
use cpd_core::models::{DetectionToken, Location, TokenKind, MEMBER_NAME};
use oxc_ast::ast::{Program, Statement};
use oxc_ast_visit::Visit;
use oxc_parser::{Kind, Token};

mod static_keys;
use static_keys::StaticKeys;

/// Keep only source facts across the request. The detector needs full locations,
/// byte ranges and normalized hashes only while preparing one segment.
#[derive(Debug, Clone)]
pub struct SourceToken {
    pub(super) raw_hash: u64,
    pub(super) start: u32,
    pub(super) end: u32,
    start_line: u32,
    end_line: u32,
    renamable: bool,
    pub(super) boundary: bool,
    substantive: bool,
}

impl SourceToken {
    pub fn lines(&self) -> (u32, u32) {
        (self.start_line, self.end_line)
    }

    pub fn offsets(&self) -> (u32, u32) {
        (self.start, self.end)
    }

    pub fn is_substantive(&self) -> bool {
        self.substantive
    }

    pub fn mark_non_substantive(&mut self) {
        self.substantive = false;
    }

    pub(super) fn end_location(&self) -> Location {
        Location::new(self.end_line, 0, self.end)
    }

    pub(super) fn rename_id(&self) -> Option<u64> {
        self.renamable
            .then_some((self.raw_hash & !MEMBER_NAME).max(1))
    }

    pub(super) fn detection_tokens(segment: &[Self]) -> Vec<DetectionToken> {
        let identifier = hash_token(TokenKind::Identifier.discriminant(), "$id", false);
        segment
            .iter()
            .map(|token| DetectionToken {
                hash: if token.renamable {
                    identifier
                } else {
                    token.raw_hash
                },
                raw_hash: token.raw_hash,
                name: token.rename_id().unwrap_or(0),
                start: Location::new(token.start_line, 0, token.start),
                end: token.end_location(),
                range: [token.start as usize, token.end as usize],
            })
            .collect()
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
        marker.substantive = false;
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
        SourceToken {
            raw_hash: hash_token(cpd_kind.discriminant(), text, false),
            renamable: cpd_kind == TokenKind::Identifier && !fixed_name,
            start,
            end,
            start_line: self.lines.line_of(start),
            end_line: self.lines.end_line_of(start, end),
            boundary: false,
            substantive: kind != DuplicationTokenKind::Other,
        }
    }
}

/// Projects tokens from the caller's OXC parse into owned detector input.
pub fn collect_tokens(program: &Program<'_>, source: &str, tokens: &[Token]) -> Vec<SourceToken> {
    let mut keys = StaticKeys::default();
    keys.visit_program(program);
    let imports: Vec<_> = program
        .body
        .iter()
        .filter_map(|stmt| match stmt {
            Statement::ImportDeclaration(decl) => Some((decl.span.start, decl.span.end)),
            _ => None,
        })
        .collect();
    let encoder = TokenEncoder::new(source);
    let mut projected = Vec::with_capacity(tokens.len());
    let mut import_index = 0;
    let mut emitted_import = None;
    for (index, token) in tokens.iter().enumerate() {
        let (start, end) = (token.start(), token.end());
        if start >= end || matches!(token.kind(), Kind::Eof | Kind::Undetermined | Kind::Skip) {
            continue;
        }
        let Some(text) = source.get(start as usize..end as usize) else {
            continue;
        };
        while imports.get(import_index).is_some_and(|&(_, e)| e <= start) {
            import_index += 1;
        }
        if imports
            .get(import_index)
            .is_some_and(|&(s, e)| s <= start && end <= e)
        {
            if emitted_import != Some(import_index) {
                let (s, e) = imports[import_index];
                projected.push(encoder.boundary(s, e));
                emitted_import = Some(import_index);
            }
            continue;
        }
        let kind = classify(token.kind());
        let fixed_name = keys.0.contains(&start)
            || index
                .checked_sub(1)
                .is_some_and(|prev| matches!(tokens[prev].kind(), Kind::Dot | Kind::QuestionDot));
        projected.push(encoder.encode(kind, text, start, end, fixed_name));
    }
    projected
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
