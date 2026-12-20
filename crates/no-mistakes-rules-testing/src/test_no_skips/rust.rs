use super::{make_finding, AllowKind};
use no_mistakes_rule_kernel::finding::RuleFinding;
use syn::{Attribute, Item, ItemFn};

pub(super) fn scan(display: &str, source: &str) -> Result<Vec<(AllowKind, RuleFinding)>, String> {
    let parsed =
        syn::parse_file(source).map_err(|err| format!("failed to parse Rust file: {err}"))?;
    let mut out = Vec::new();
    visit_items(&parsed.items, display, &mut out);
    Ok(out)
}

fn visit_items(items: &[Item], display: &str, out: &mut Vec<(AllowKind, RuleFinding)>) {
    for item in items {
        match item {
            Item::Mod(m) => {
                if let Some((_, inner)) = &m.content {
                    visit_items(inner, display, out);
                }
            }
            Item::Fn(func) => scan_fn(func, display, out),
            _ => {}
        }
    }
}

fn scan_fn(func: &ItemFn, display: &str, out: &mut Vec<(AllowKind, RuleFinding)>) {
    if !func.attrs.iter().any(is_test_attr) {
        return;
    }
    let name = &func.sig.ident;
    for attr in &func.attrs {
        let segs = attr_segments(attr);
        let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
        let line = attr.pound_token.span.start().line;
        if refs.as_slice() == ["ignore"] {
            out.push(make_finding(
                display,
                line,
                AllowKind::Ignore,
                format!(
                    "Rust test `{name}` is marked `#[ignore]`; fix or remove the skip so CI runs it."
                ),
            ));
        } else if refs.as_slice() == ["cfg"] && is_always_false_cfg(attr) {
            out.push(make_finding(
                display,
                line,
                AllowKind::Conditional,
                format!(
                    "Rust test `{name}` is disabled with `#[cfg(any())]`; fix or remove the conditional skip."
                ),
            ));
        } else if refs.as_slice() == ["cfg_attr"] && cfg_attr_has_ignore(attr) {
            out.push(make_finding(
                display,
                line,
                AllowKind::Conditional,
                format!(
                    "Rust test `{name}` is conditionally ignored with `#[cfg_attr(..., ignore)]`; fix or remove the conditional skip."
                ),
            ));
        }
    }
}

fn is_test_attr(attr: &Attribute) -> bool {
    let segs = attr_segments(attr);
    let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
    matches!(
        refs.as_slice(),
        ["test"]
            | ["core", "prelude", "v1", "test"]
            | ["tokio", "test"]
            | ["async_std", "test"]
            | ["actix_rt", "test"]
            | ["rstest"]
    )
}

fn is_always_false_cfg(attr: &Attribute) -> bool {
    let Ok(list) = attr.meta.require_list() else {
        return false;
    };
    let text: String = list
        .tokens
        .to_string()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    matches!(text.as_str(), "any()" | "false")
}

fn cfg_attr_has_ignore(attr: &Attribute) -> bool {
    let Ok(list) = attr.meta.require_list() else {
        return false;
    };
    let text = list.tokens.to_string();
    text.split(',').skip(1).any(|part| {
        let trimmed = part.trim();
        trimmed == "ignore" || trimmed.starts_with("ignore ") || trimmed.starts_with("ignore=")
    })
}

fn attr_segments(attr: &Attribute) -> Vec<String> {
    attr.path()
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect()
}
