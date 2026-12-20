use super::super::declaration_lines::{declaration_records, DeclarationRecords};
use super::rust_syn;
use regex::Regex;
use std::sync::OnceLock;

pub(super) fn fallback_declarations(masked: &str) -> DeclarationRecords {
    let decls = rust_decl_re().captures_iter(masked).filter_map(|cap| {
        let kw = cap.get(1)?.as_str();
        let name = cap.get(2)?;
        let kind = match kw {
            "fn" => "function",
            "struct" => "struct",
            "enum" => "enum",
            "trait" => "interface",
            "type" => "type",
            "mod" => "module",
            "const" => "const",
            "static" => "var",
            _ => "declaration",
        };
        Some((name.as_str().to_string(), name.start(), kind))
    });
    let macros = rust_macro_re().captures_iter(masked).filter_map(|cap| {
        let name = cap.get(1)?;
        Some((name.as_str().to_string(), name.start(), "macro"))
    });
    declaration_records(masked, decls.chain(macros))
}

pub(super) fn fallback_references(masked: &str) -> Vec<String> {
    let mut values: Vec<String> = rust_ref_re()
        .captures_iter(masked)
        .filter_map(|cap| {
            let ident = cap.get(1)?.as_str();
            (!rust_syn::is_rust_keyword_or_primitive(ident)).then(|| ident.to_string())
        })
        .collect();
    values.sort();
    values.dedup();
    values
}

fn rust_decl_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?m)^\s*pub(?:\([^)]+\))?\s+(?:async\s+)?(fn|struct|enum|trait|type|mod|const|static)\s+([A-Za-z_]\w*)",
        )
        .expect("decl")
    })
}

fn rust_macro_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^\s*macro_rules!\s+([A-Za-z_]\w*)").expect("macro"))
}

fn rust_ref_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b([A-Za-z_][A-Za-z0-9_]*)\b").expect("ref"))
}
