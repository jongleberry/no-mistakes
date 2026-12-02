use proc_macro2::Span;
use syn::spanned::Spanned;
use syn::{ImplItem, Item, Macro, Token, TraitItem};

pub(super) fn executable_spans(source: &str) -> Option<Vec<(u32, u32)>> {
    let parsed = syn::parse_file(source).ok()?;
    let mut spans = Vec::new();
    collect_items(&parsed.items, &mut spans);
    Some(spans)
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
