use super::super::declaration_lines::{declaration_lines, declaration_matches, DeclarationLines};
use regex::Regex;
use std::sync::OnceLock;

pub(super) fn extract_go_declarations(source: &str) -> DeclarationLines {
    let direct = declaration_matches(source, go_decl_re());
    let groups = go_group_decl_re()
        .captures_iter(source)
        .filter_map(|capture| capture.get(1))
        .flat_map(|group| {
            declaration_matches(group.as_str(), go_exported_ident_re())
                .map(move |(name, offset)| (name, group.start() + offset))
        });
    declaration_lines(source, direct.chain(groups))
}

fn go_decl_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?m)^\s*(?:func\s+(?:\([^)]+\)\s+)?|type\s+|var\s+|const\s+)([A-Z][A-Za-z0-9_]*)",
        )
        .expect("func")
    })
}

fn go_group_decl_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^\s*(?:const|var|type)\s*\((?s)(.*?)\)").expect("group"))
}

fn go_exported_ident_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?m)^\s*([A-Z][A-Za-z0-9_]*)").expect("exported"))
}
