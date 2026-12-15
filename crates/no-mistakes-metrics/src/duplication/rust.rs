mod fixed_names;

use super::{DuplicationTokenKind, SourceToken, TokenEncoder};
use fixed_names::collect_fixed_names;
use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};
use std::collections::BTreeSet;

const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
    "return", "self", "Self", "static", "struct", "super", "trait", "type", "unsafe", "use",
    "where", "while",
];

/// Parses Rust source with `proc-macro2` and `syn` and projects duplication tokens.
pub fn collect_rust_tokens(source: &str) -> syn::Result<Vec<SourceToken>> {
    let offset = leading_bom_and_shebang_len(source);
    let stream: TokenStream = source[offset..].parse()?;
    let ast: syn::File = syn::parse2(stream.clone())?;
    let fixed = collect_fixed_names(&ast, offset);

    let mut collector = RustTokenCollector {
        source,
        offset,
        encoder: TokenEncoder::new(source),
        fixed,
        prev_was_member_sep: false,
        tokens: Vec::new(),
    };
    collector.walk(stream);
    Ok(collector.tokens)
}

fn leading_bom_and_shebang_len(source: &str) -> usize {
    let mut offset = if source.starts_with('\u{FEFF}') { 3 } else { 0 };
    let rest = &source[offset..];
    if rest.starts_with("#!") && !rest.starts_with("#![") {
        offset += rest.find('\n').map_or(rest.len(), |idx| idx + 1);
    }
    offset
}

struct RustTokenCollector<'a> {
    source: &'a str,
    offset: usize,
    encoder: TokenEncoder,
    fixed: BTreeSet<u32>,
    prev_was_member_sep: bool,
    tokens: Vec<SourceToken>,
}

impl RustTokenCollector<'_> {
    fn walk(&mut self, stream: TokenStream) {
        let mut iter = stream.into_iter().peekable();
        while let Some(tree) = iter.next() {
            match tree {
                TokenTree::Group(group) => self.walk_group(group),
                TokenTree::Ident(ident) => self.push_ident(ident.span().byte_range()),
                TokenTree::Literal(lit) => self.push_span(
                    DuplicationTokenKind::Literal,
                    lit.span().byte_range(),
                    false,
                ),
                TokenTree::Punct(punct) => self.push_punct(punct, &mut iter),
            }
        }
    }

    fn walk_group(&mut self, group: proc_macro2::Group) {
        if self.skip_doc(group.span().byte_range().start) {
            return;
        }
        let (open, close) = match group.delimiter() {
            Delimiter::Parenthesis => (Some("("), Some(")")),
            Delimiter::Brace => (Some("{"), Some("}")),
            Delimiter::Bracket => (Some("["), Some("]")),
            Delimiter::None => (None, None),
        };
        if let Some(text) = open {
            self.push(
                DuplicationTokenKind::Other,
                text,
                group.span_open().byte_range(),
                false,
            );
        }
        self.walk(group.stream());
        if let Some(text) = close {
            self.push(
                DuplicationTokenKind::Other,
                text,
                group.span_close().byte_range(),
                false,
            );
        }
    }

    fn push_ident(&mut self, range: std::ops::Range<usize>) {
        if self.skip_doc(range.start) {
            return;
        }
        let start = self.offset + range.start;
        let text = self
            .source
            .get(start..self.offset + range.end)
            .unwrap_or("");
        let (kind, fixed) = if RUST_KEYWORDS.contains(&text) {
            (DuplicationTokenKind::Keyword, false)
        } else if matches!(text, "true" | "false") {
            (DuplicationTokenKind::Literal, false)
        } else {
            let fixed = self.prev_was_member_sep || self.fixed.contains(&(start as u32));
            (DuplicationTokenKind::Identifier, fixed)
        };
        self.push(kind, text, range, fixed);
    }

    fn push_span(
        &mut self,
        kind: DuplicationTokenKind,
        range: std::ops::Range<usize>,
        fixed: bool,
    ) {
        if self.skip_doc(range.start) {
            return;
        }
        let text = self
            .source
            .get(self.offset + range.start..self.offset + range.end)
            .unwrap_or("");
        self.push(kind, text, range, fixed);
    }

    fn push_punct(
        &mut self,
        punct: proc_macro2::Punct,
        iter: &mut std::iter::Peekable<proc_macro2::token_stream::IntoIter>,
    ) {
        let range = punct.span().byte_range();
        if self.skip_doc(range.start) {
            return;
        }
        let mut end = range.end;
        let mut spacing = punct.spacing();
        while spacing == Spacing::Joint {
            let Some(TokenTree::Punct(next)) = iter.peek() else {
                break;
            };
            let next_range = next.span().byte_range();
            if next_range.start != end {
                break;
            }
            end = next_range.end;
            spacing = next.spacing();
            iter.next();
        }
        let text = self
            .source
            .get(self.offset + range.start..self.offset + end)
            .unwrap_or("");
        self.push(DuplicationTokenKind::Other, text, range.start..end, false);
        self.prev_was_member_sep = matches!(text, "." | "::");
    }

    fn skip_doc(&mut self, rel_start: usize) -> bool {
        let is_doc = self
            .source
            .get(self.offset + rel_start..)
            .is_some_and(|tail| tail.starts_with("//") || tail.starts_with("/*"));
        if is_doc {
            self.prev_was_member_sep = false;
        }
        is_doc
    }

    fn push(
        &mut self,
        kind: DuplicationTokenKind,
        text: &str,
        range: std::ops::Range<usize>,
        fixed: bool,
    ) {
        self.prev_was_member_sep = false;
        let (start, end) = (self.offset + range.start, self.offset + range.end);
        if start < end && !text.is_empty() {
            let tok = self
                .encoder
                .encode(kind, text, start as u32, end as u32, fixed);
            self.tokens.push(tok);
        }
    }
}
