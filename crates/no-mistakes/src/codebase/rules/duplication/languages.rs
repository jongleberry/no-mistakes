use crate::codebase::rules::complexity::is_ts_source;
use std::path::Path;

/// Language family used to select tokenizer, suppression syntax, and comparison bucket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DuplicationLanguage {
    JsTs,
    Rust,
    Python,
    Go,
    Java,
    Kotlin,
    CSharp,
    Swift,
    Dart,
    Ruby,
    Php,
    Elixir,
    Bash,
}

impl DuplicationLanguage {
    pub fn from_path(path: &Path) -> Option<Self> {
        if is_ts_source(path) {
            return Some(Self::JsTs);
        }
        let ext = path.extension()?.to_str()?;
        if ext.eq_ignore_ascii_case("rs") {
            Some(Self::Rust)
        } else if ext.eq_ignore_ascii_case("py") {
            Some(Self::Python)
        } else if ext.eq_ignore_ascii_case("go") {
            Some(Self::Go)
        } else if ext.eq_ignore_ascii_case("java") {
            Some(Self::Java)
        } else if ext.eq_ignore_ascii_case("kt") || ext.eq_ignore_ascii_case("kts") {
            Some(Self::Kotlin)
        } else if ext.eq_ignore_ascii_case("cs") {
            Some(Self::CSharp)
        } else if ext.eq_ignore_ascii_case("swift") {
            Some(Self::Swift)
        } else if ext.eq_ignore_ascii_case("dart") {
            Some(Self::Dart)
        } else if ext.eq_ignore_ascii_case("rb") {
            Some(Self::Ruby)
        } else if ext.eq_ignore_ascii_case("php") {
            Some(Self::Php)
        } else if ext.eq_ignore_ascii_case("ex") || ext.eq_ignore_ascii_case("exs") {
            Some(Self::Elixir)
        } else if ext.eq_ignore_ascii_case("sh") || ext.eq_ignore_ascii_case("bash") {
            Some(Self::Bash)
        } else {
            None
        }
    }

    pub(crate) fn display_name(self) -> &'static str {
        match self {
            Self::JsTs => "TS/JS",
            Self::Python => "Python",
            Self::Rust => "Rust",
            Self::Go => "Go",
            Self::Java => "Java",
            Self::Kotlin => "Kotlin",
            Self::CSharp => "C#",
            Self::Swift => "Swift",
            Self::Dart => "Dart",
            Self::Ruby => "Ruby",
            Self::Php => "PHP",
            Self::Elixir => "Elixir",
            Self::Bash => "Bash",
        }
    }

    pub(crate) fn tree_sitter_language(self) -> Option<tree_sitter::Language> {
        Some(match self {
            Self::JsTs | Self::Python => return None,
            Self::Rust => tree_sitter_rust::LANGUAGE.into(),
            Self::Go => tree_sitter_go::LANGUAGE.into(),
            Self::Java => tree_sitter_java::LANGUAGE.into(),
            Self::Kotlin => tree_sitter_kotlin_ng::LANGUAGE.into(),
            Self::CSharp => tree_sitter_c_sharp::LANGUAGE.into(),
            Self::Swift => tree_sitter_swift::LANGUAGE.into(),
            Self::Dart => tree_sitter_dart::LANGUAGE.into(),
            Self::Ruby => tree_sitter_ruby::LANGUAGE.into(),
            Self::Php => tree_sitter_php::LANGUAGE_PHP.into(),
            Self::Elixir => tree_sitter_elixir::LANGUAGE.into(),
            Self::Bash => tree_sitter_bash::LANGUAGE.into(),
        })
    }
}

pub(super) fn is_comment_kind(kind: &str) -> bool {
    matches!(
        kind,
        "comment"
            | "line_comment"
            | "block_comment"
            | "multiline_comment"
            | "documentation_comment"
            | "doc_comment"
            | "shebang"
    )
}

pub(super) fn is_header_boundary(
    language: DuplicationLanguage,
    node: tree_sitter::Node<'_>,
    kind: &str,
    parent: Option<&str>,
    grandparent: Option<&str>,
) -> bool {
    matches!(
        kind,
        "import_declaration"
            | "package_clause"
            | "package_declaration"
            | "package_header"
            | "import_header"
            | "import_list"
            | "using_directive"
            | "namespace_use_declaration"
            | "php_tag"
    ) || (language == DuplicationLanguage::Kotlin && kind == "import")
        || (language == DuplicationLanguage::Php
            && kind == "namespace_definition"
            && node.child_by_field_name("body").is_none())
        || (language == DuplicationLanguage::Php
            && parent == Some("namespace_definition")
            && kind != "compound_statement")
        || (language == DuplicationLanguage::CSharp
            && (kind == "file_scoped_namespace_declaration"
                || (parent == Some("namespace_declaration") && kind != "declaration_list")
                || (parent == Some("declaration_list")
                    && grandparent == Some("namespace_declaration")
                    && matches!(kind, "{" | "}"))))
}

pub(super) fn is_non_substantive_context(language: DuplicationLanguage, text: &str) -> bool {
    language == DuplicationLanguage::Ruby && text == "end"
}
