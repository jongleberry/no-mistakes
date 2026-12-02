use proc_macro2::Span;
use ra_ap_rustc_lexer::{strip_shebang, tokenize, FrontmatterAllowed, TokenKind};
use std::collections::BTreeSet;
use syn::spanned::Spanned;
use syn::{ImplItem, Item, Macro, Token, TraitItem};

pub(super) fn first_executable_line(source: &str, added: &BTreeSet<u32>) -> Option<Option<u32>> {
    let spans = executable_spans(source)?;
    if !added.iter().any(|&line| super::overlaps(&spans, line)) {
        return Some(None);
    }
    let code_spans = code_line_spans(source);
    Some(
        added
            .iter()
            .copied()
            .find(|&line| super::overlaps(&spans, line) && contains_sorted_span(&code_spans, line)),
    )
}

pub(super) fn executable_spans(source: &str) -> Option<Vec<(u32, u32)>> {
    let parsed = syn::parse_file(source).ok()?;
    let mut spans = Vec::new();
    collect_items(&parsed.items, &mut spans);
    Some(spans)
}

fn code_line_spans(source: &str) -> Vec<(u32, u32)> {
    let mut code_spans: Vec<(u32, u32)> = Vec::new();
    let mut offset = strip_shebang(source).unwrap_or(0);
    let mut line = 1u32;
    for token in tokenize(&source[offset..], FrontmatterAllowed::No) {
        let end = offset + token.len as usize;
        let newlines = memchr::memchr_iter(b'\n', &source.as_bytes()[offset..end]).count() as u32;
        let end_line = line + newlines;
        if !matches!(
            token.kind,
            TokenKind::Whitespace | TokenKind::LineComment { .. } | TokenKind::BlockComment { .. }
        ) {
            match code_spans.last_mut() {
                Some(last) if line <= last.1.saturating_add(1) => {
                    last.1 = last.1.max(end_line);
                }
                _ => code_spans.push((line, end_line)),
            }
        }
        offset = end;
        line = end_line;
    }
    code_spans
}

fn contains_sorted_span(spans: &[(u32, u32)], line: u32) -> bool {
    let idx = spans.partition_point(|&(_, end)| end < line);
    spans.get(idx).is_some_and(|&(start, _)| line >= start)
}

fn collect_items(items: &[Item], spans: &mut Vec<(u32, u32)>) {
    for item in items {
        match item {
            Item::Fn(func) => push_span(spans, func.sig.span(), func.block.span()),
            Item::Const(item) => push_span(spans, item.const_token.span(), item.semi_token.span()),
            Item::Static(item) => {
                push_span(spans, item.static_token.span(), item.semi_token.span());
            }
            Item::Macro(item) => push_macro_span(spans, &item.mac, item.semi_token.as_ref()),
            Item::Verbatim(tokens) => push_span(spans, tokens.span(), tokens.span()),
            Item::Mod(module) => {
                if let Some((_, inner)) = &module.content {
                    collect_items(inner, spans);
                }
            }
            Item::Impl(block) => collect_impl_items(&block.items, spans),
            Item::Trait(item) => collect_trait_items(&item.items, spans),
            _ => {}
        }
    }
}

fn collect_impl_items(items: &[ImplItem], spans: &mut Vec<(u32, u32)>) {
    for item in items {
        match item {
            ImplItem::Fn(func) => push_span(spans, func.sig.span(), func.block.span()),
            ImplItem::Const(item) => {
                push_span(spans, item.const_token.span(), item.semi_token.span());
            }
            ImplItem::Macro(item) => push_macro_span(spans, &item.mac, item.semi_token.as_ref()),
            ImplItem::Verbatim(tokens) => push_span(spans, tokens.span(), tokens.span()),
            _ => {}
        }
    }
}

fn collect_trait_items(items: &[TraitItem], spans: &mut Vec<(u32, u32)>) {
    for item in items {
        match item {
            TraitItem::Fn(func) => {
                if let Some(block) = &func.default {
                    push_span(spans, func.sig.span(), block.span());
                }
            }
            TraitItem::Const(item) if item.default.is_some() => {
                push_span(spans, item.const_token.span(), item.semi_token.span());
            }
            TraitItem::Macro(item) => push_macro_span(spans, &item.mac, item.semi_token.as_ref()),
            TraitItem::Verbatim(tokens) => push_span(spans, tokens.span(), tokens.span()),
            _ => {}
        }
    }
}

fn push_macro_span(spans: &mut Vec<(u32, u32)>, mac: &Macro, semi: Option<&Token![;]>) {
    let end = semi.map_or_else(|| mac.span(), Spanned::span);
    push_span(spans, mac.span(), end);
}

fn push_span(spans: &mut Vec<(u32, u32)>, start: Span, end: Span) {
    spans.push((start.start().line as u32, end.end().line as u32));
}
