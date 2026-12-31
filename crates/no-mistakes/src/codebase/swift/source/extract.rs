use super::patterns::{
    swift_call_ref_regex, swift_declaration_regex, swift_function_regex, swift_macro_ref_regex,
    swift_property_regex, swift_reference_keywords, swift_reference_regex,
};
use super::sorted_unique;
use crate::codebase::lang_frontends::declaration_lines::{declaration_records, DeclarationRecords};

pub(super) fn extract_declarations(
    tree: &tree_sitter::Tree,
    source: &str,
    declaration_mask: &str,
) -> DeclarationRecords {
    // Fall back to the wider scan when the syntax tree has errors (for example
    // broken interpolation, multi-hash regex literals, or unbalanced `#if` blocks).
    if no_mistakes_rule_kernel::syntax::has_syntax_error(tree.root_node()) {
        return extract_declarations_legacy(declaration_mask);
    }
    super::extract_ast::extract_ast_declarations(tree.root_node(), source)
}

fn extract_declarations_legacy(source: &str) -> DeclarationRecords {
    let types = swift_declaration_regex()
        .captures_iter(source)
        .filter_map(|cap| {
            let kw = cap.get(1)?.as_str();
            let name = cap.get(2)?;
            if matches!(
                name.as_str(),
                "func"
                    | "let"
                    | "var"
                    | "class"
                    | "static"
                    | "init"
                    | "deinit"
                    | "subscript"
                    | "final"
                    | "override"
            ) {
                return None;
            }
            let kind = match kw {
                "struct" => "struct",
                "class" | "actor" => "class",
                "enum" => "enum",
                "protocol" => "interface",
                "typealias" | "extension" => "type",
                "macro" => "macro",
                _ => "declaration",
            };
            Some((name.as_str().to_string(), name.start(), kind))
        });
    let funcs = swift_function_regex()
        .captures_iter(source)
        .filter_map(|cap| {
            let name = cap.get(1)?;
            Some((name.as_str().to_string(), name.start(), "function"))
        });
    let props = swift_property_regex()
        .captures_iter(source)
        .filter_map(|cap| {
            let kind = if cap.get(1)?.as_str() == "let" {
                "let"
            } else {
                "var"
            };
            let name = cap.get(2)?;
            Some((name.as_str().to_string(), name.start(), kind))
        });
    declaration_records(source, types.chain(funcs).chain(props))
}

pub(super) fn extract_references(source: &str) -> Vec<String> {
    let keywords = swift_reference_keywords();
    let basic = swift_reference_regex()
        .captures_iter(source)
        .filter_map(|cap| {
            let raw = cap.get(0)?.as_str().trim_start_matches('.');
            (!keywords.contains(raw)).then(|| raw.to_string())
        });
    let macros = swift_macro_ref_regex()
        .captures_iter(source)
        .filter_map(|cap| {
            let raw = cap.get(1)?.as_str();
            (!keywords.contains(raw)).then(|| raw.to_string())
        });
    let calls = swift_call_ref_regex()
        .captures_iter(source)
        .filter_map(|cap| {
            let m = cap.get(1)?;
            let raw = m.as_str();
            if keywords.contains(raw) || is_swift_decl_keyword_before(source, m.start()) {
                return None;
            }
            Some(raw.to_string())
        });
    sorted_unique(basic.chain(macros).chain(calls))
}

fn is_swift_decl_keyword_before(source: &str, offset: usize) -> bool {
    let prefix = source[..offset].trim_end();
    let prev = prefix
        .rsplit(|ch: char| !ch.is_alphanumeric() && ch != '_')
        .next()
        .unwrap_or("");
    matches!(prev, "func" | "macro")
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
