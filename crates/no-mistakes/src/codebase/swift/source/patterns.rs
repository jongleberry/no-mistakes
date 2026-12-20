use regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

static IMPORT: OnceLock<Regex> = OnceLock::new();
static DECLARATION: OnceLock<Regex> = OnceLock::new();
static FUNCTION: OnceLock<Regex> = OnceLock::new();
static PROPERTY: OnceLock<Regex> = OnceLock::new();
static REFERENCE: OnceLock<Regex> = OnceLock::new();
static MACRO_REF: OnceLock<Regex> = OnceLock::new();
static CALL_REF: OnceLock<Regex> = OnceLock::new();
static ENDPOINT_PATH: OnceLock<Regex> = OnceLock::new();
static INTERPOLATION: OnceLock<Regex> = OnceLock::new();
static REFERENCE_KEYWORDS: OnceLock<HashSet<&'static str>> = OnceLock::new();

pub(super) fn swift_import_regex() -> &'static Regex {
    IMPORT.get_or_init(|| {
        Regex::new(
            r"(?m)(?:^|;)\s*(?:(?:@[A-Za-z_][A-Za-z0-9_]*(?:\([^)]*\))?|\b(?:public|package|internal|private|fileprivate)\b)\s+)*import\s+(?:(?:typealias|struct|class|enum|protocol|let|var|func)\s+)?(`?[_\p{XID_Start}][_\p{XID_Continue}]*`?)(?:[\s.;]|$)",
        )
        .expect("valid import regex")
    })
}

pub(super) fn swift_declaration_regex() -> &'static Regex {
    DECLARATION.get_or_init(|| {
        Regex::new(r"\b(?:public\s+|package\s+|internal\s+|private\s+|fileprivate\s+|open\s+|final\s+|static\s+|class\s+)*\b(struct|class|actor|enum|protocol|extension|typealias|macro)\s+([A-Za-z_][A-Za-z0-9_]*)")
            .expect("valid declaration regex")
    })
}

pub(super) fn swift_function_regex() -> &'static Regex {
    FUNCTION.get_or_init(|| {
        Regex::new(r"\b(?:static\s+|class\s+)?func\s+([A-Za-z_][A-Za-z0-9_]*)")
            .expect("valid function regex")
    })
}

pub(super) fn swift_property_regex() -> &'static Regex {
    PROPERTY.get_or_init(|| {
        Regex::new(r"\b(?:static\s+|class\s+)?(let|var)\s+([A-Za-z_][A-Za-z0-9_]*)")
            .expect("valid property regex")
    })
}

pub(super) fn swift_reference_regex() -> &'static Regex {
    REFERENCE.get_or_init(|| {
        Regex::new(r"\b[A-Z_][A-Za-z0-9_]*\b|\.[A-Za-z_][A-Za-z0-9_]*\b")
            .expect("valid reference regex")
    })
}

pub(super) fn swift_macro_ref_regex() -> &'static Regex {
    MACRO_REF.get_or_init(|| Regex::new(r"#([A-Za-z_][A-Za-z0-9_]*)\b").expect("valid macro regex"))
}

pub(super) fn swift_call_ref_regex() -> &'static Regex {
    CALL_REF.get_or_init(|| Regex::new(r"\b([a-z][A-Za-z0-9_]*)\s*\(").expect("valid call regex"))
}

pub(super) fn swift_endpoint_path_regex() -> &'static Regex {
    ENDPOINT_PATH.get_or_init(|| {
        Regex::new(r#"path\s*:\s*\"([^\"]+)\""#).expect("valid endpoint path regex")
    })
}

pub(super) fn swift_interpolation_regex() -> &'static Regex {
    INTERPOLATION.get_or_init(|| Regex::new(r#"\\\([^)]*\)"#).expect("valid interpolation regex"))
}

pub(super) fn swift_reference_keywords() -> &'static HashSet<&'static str> {
    REFERENCE_KEYWORDS.get_or_init(|| {
        [
            "Array",
            "Bool",
            "Data",
            "Dictionary",
            "Double",
            "Error",
            "False",
            "Float",
            "Int",
            "Nil",
            "Optional",
            "Result",
            "Self",
            "Set",
            "String",
            "True",
            "Void",
            "actor",
            "as",
            "associatedtype",
            "await",
            "break",
            "case",
            "catch",
            "class",
            "continue",
            "default",
            "defer",
            "deinit",
            "do",
            "else",
            "enum",
            "extension",
            "false",
            "fallthrough",
            "for",
            "func",
            "guard",
            "if",
            "import",
            "in",
            "init",
            "is",
            "let",
            "macro",
            "nil",
            "operator",
            "precedencegroup",
            "protocol",
            "repeat",
            "rethrows",
            "return",
            "self",
            "struct",
            "subscript",
            "super",
            "switch",
            "throw",
            "throws",
            "true",
            "try",
            "typealias",
            "var",
            "where",
            "while",
        ]
        .into_iter()
        .collect()
    })
}
