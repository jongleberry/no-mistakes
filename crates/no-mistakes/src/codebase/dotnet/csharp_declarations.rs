use crate::codebase::lang_frontends::declaration_lines::DeclarationRecords;
use regex::Regex;
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub(super) fn extract_csharp_declarations(source: &str) -> DeclarationRecords {
    let newlines: Vec<_> = source
        .match_indices('\n')
        .map(|(offset, _)| offset)
        .collect();
    let mut records: BTreeMap<String, (u8, u32, &'static str)> = BTreeMap::new();
    let line_of = |offset: usize| newlines.partition_point(|newline| *newline < offset) as u32 + 1;
    let mut insert = |name: &str, offset: usize, kind: &'static str, priority: u8| {
        let line = line_of(offset);
        records
            .entry(name.to_string())
            .and_modify(|(prev_prio, prev_line, prev_kind)| {
                if priority < *prev_prio || (priority == *prev_prio && line < *prev_line) {
                    *prev_prio = priority;
                    *prev_line = line;
                    *prev_kind = kind;
                }
            })
            .or_insert((priority, line, kind));
    };

    for cap in type_decl_regex().captures_iter(source) {
        if let (Some(kw), Some(name)) = (cap.get(1), cap.get(2)) {
            let kind = match kw.as_str() {
                "struct" => "struct",
                "interface" => "interface",
                "enum" => "enum",
                "class" | "record" => "class",
                text if text.ends_with("struct") => "struct",
                _ => "class",
            };
            insert(name.as_str(), name.start(), kind, 0);
        }
    }
    for cap in delegate_regex().captures_iter(source) {
        if let Some(name) = cap.get(1) {
            insert(name.as_str(), name.start(), "delegate", 0);
        }
    }
    for cap in const_regex().captures_iter(source) {
        if let Some(name) = cap.get(1) {
            insert(name.as_str(), name.start(), "const", 1);
        }
    }
    for cap in method_regex().captures_iter(source) {
        if let (Some(ret), Some(name)) = (cap.get(1), cap.get(2)) {
            if matches!(
                ret.as_str(),
                "delegate" | "class" | "struct" | "interface" | "enum" | "record"
            ) {
                continue;
            }
            insert(name.as_str(), name.start(), "function", 1);
        }
    }
    for cap in property_regex().captures_iter(source) {
        if let Some(name) = cap.get(1) {
            insert(name.as_str(), name.start(), "property", 1);
        }
    }

    records
        .into_iter()
        .map(|(name, (_, line, kind))| (name, (line, kind)))
        .collect()
}

pub(super) fn mask_csharp_declaration_names(source: &str) -> String {
    let mut masked = source.as_bytes().to_vec();
    let mut blank = |m: regex::Match<'_>| {
        for byte in &mut masked[m.start()..m.end()] {
            if !matches!(*byte, b'\n' | b'\r') {
                *byte = b' ';
            }
        }
    };
    // Keep type declarations unmasked so `partial` type declarations remain linked across files.
    for cap in const_regex().captures_iter(source) {
        if let Some(name) = cap.get(1) {
            blank(name);
        }
    }
    for cap in method_regex().captures_iter(source) {
        if let (Some(ret), Some(name)) = (cap.get(1), cap.get(2)) {
            if !matches!(
                ret.as_str(),
                "delegate" | "class" | "struct" | "interface" | "enum" | "record"
            ) {
                blank(name);
            }
        }
    }
    for cap in property_regex().captures_iter(source) {
        if let Some(name) = cap.get(1) {
            blank(name);
        }
    }
    String::from_utf8(masked).expect("masking replaces ASCII identifier bytes with spaces")
}

fn type_decl_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b(?:(?:public|internal|private|protected|sealed|abstract|static|partial|readonly)\s+)*(record\s+struct|record\s+class|class|struct|interface|enum|record)\s+([A-Za-z_][A-Za-z0-9_]*)")
            .expect("valid regex")
    })
}

fn delegate_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b(?:(?:public|internal|private|protected|new|unsafe)\s+)*delegate\s+[\w.<>,\[\]?\s]+\s+([A-Za-z_][A-Za-z0-9_]*)\s*(?:<[^>]*>)?\s*\(")
            .expect("valid regex")
    })
}

fn const_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b(?:public|internal|protected)\s+const\s+[\w.<>,\[\]?]+\s+([A-Za-z_][A-Za-z0-9_]*)\b")
            .expect("valid regex")
    })
}

fn method_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b(?:public|internal|protected)\s+(?:(?:static|async|virtual|override|new|partial|extern|unsafe|sealed|abstract)\s+)*([\w.<>,\[\]?]+)\s+([A-Za-z_][A-Za-z0-9_]*)\s*(?:<[^>]*>)?\s*\(")
            .expect("valid regex")
    })
}

fn property_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b(?:public|internal|protected)\s+(?:(?:static|virtual|override|new|sealed|abstract|readonly|required|extern|unsafe)\s+)*[\w.<>,\[\]?]+\s+([A-Za-z_][A-Za-z0-9_]*)\s*(?:\{\s*(?:(?:public|internal|protected|private)\s+)?(?:get|set|init)\b|=>)")
            .expect("valid regex")
    })
}
