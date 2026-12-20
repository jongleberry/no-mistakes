use crate::codebase::lang_frontends::declaration_lines::unzip_declaration_records;
use regex::Regex;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::{
    csharp_attributes::collect_attribute_flags_from_tree,
    csharp_declarations::{extract_csharp_declarations, parse_csharp_tree},
    csharp_http,
    csharp_member_refs::extract_csharp_member_refs,
    csharp_strip::strip_comments_and_strings,
    DotnetFileFacts,
};

pub(crate) fn parse_csharp_file_with_sources(
    path: &Path,
    project: Option<PathBuf>,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> Option<DotnetFileFacts> {
    let source = crate::codebase::ts_source::SourceStore::read_optional(sources, path)?;
    let tree = parse_csharp_tree(&source);
    let stripped = strip_comments_and_strings(&source);
    let csharp_decls = extract_csharp_declarations(&tree, &source);
    let (declarations, declaration_lines, declaration_kinds) =
        unzip_declaration_records(csharp_decls.records);
    let refs_source = crate::codebase::rules::csharp_code_mask(&csharp_decls.masked_source);
    let references = extract_references(&refs_source);
    let member_refs = extract_csharp_member_refs(&tree, &source);
    let attributes = collect_attribute_flags_from_tree(&tree, &source);
    let routes = csharp_http::extract_http_route_facts(&source);
    let route_handlers = crate::codebase::lang_frontends::route_pairs_from_facts(&routes);
    let http_call_facts = crate::codebase::lang_frontends::extract_dotnet_facts(&source);
    let http_calls = crate::codebase::lang_frontends::call_paths_from_facts(&http_call_facts);
    let mut file = DotnetFileFacts {
        path: path.to_path_buf(),
        project,
        uncertain_resolution_projects: Default::default(),
        namespace: extract_namespace(&stripped),
        usings: extract_usings(&stripped),
        declarations,
        declaration_lines,
        declaration_kinds,
        member_owners: csharp_decls.member_owners,
        member_refs,
        references,
        has_test_methods: false,
        test_classes: Default::default(),
        filter_blocker: attributes.filter_blocker,
        is_support: attributes.is_support,
        has_assembly_attribute: attributes.has_assembly,
        attributes: attributes.imports,
        methods: extract_methods(&stripped),
        route_handlers,
        routes,
        http_calls,
        http_call_facts,
    };
    if file.project.is_none() {
        super::csharp_attributes::resolve_pending(&mut file, &[]);
    }
    Some(file)
}

fn extract_namespace(source: &str) -> Option<String> {
    csharp_file_namespace_regex()
        .captures(source)
        .or_else(|| csharp_block_namespace_regex().captures(source))
        .and_then(|cap| cap.get(1).map(|m| m.as_str().to_string()))
}

fn extract_usings(source: &str) -> Vec<String> {
    sorted_unique(
        csharp_using_regex()
            .captures_iter(source)
            .filter_map(|cap| cap.get(1).map(|m| m.as_str().to_string())),
    )
}

fn extract_methods(source: &str) -> Vec<String> {
    sorted_unique(
        csharp_method_regex()
            .captures_iter(source)
            .filter_map(|cap| cap.get(1).map(|m| m.as_str().to_string())),
    )
}

fn extract_references(source: &str) -> Vec<String> {
    let keywords = csharp_reference_keywords();
    sorted_unique(
        csharp_reference_regex()
            .captures_iter(source)
            .filter_map(|cap| {
                let raw = cap.get(0)?.as_str();
                (raw.starts_with('@') || !keywords.contains(raw))
                    .then(|| raw.trim_start_matches('@').to_string())
            }),
    )
}

pub(super) fn csharp_reference_keywords() -> &'static HashSet<&'static str> {
    CSHARP_REFERENCE_KEYWORDS.get_or_init(|| {
        [
            "Console",
            "DateTime",
            "Exception",
            "False",
            "List",
            "Math",
            "Nullable",
            "Object",
            "String",
            "Task",
            "True",
            "ValueTask",
        ]
        .into_iter()
        .chain("abstract as base bool break byte case catch char checked class const continue decimal default delegate do double else enum event explicit extern false finally fixed float for foreach goto if implicit in int interface internal is lock long namespace new null object operator out override params private protected public readonly ref return sbyte sealed short sizeof stackalloc static string struct switch this throw true try typeof uint ulong unchecked unsafe ushort using virtual void volatile while".split_whitespace())
        .collect()
    })
}

static CSHARP_FILE_NAMESPACE_REGEX: OnceLock<Regex> = OnceLock::new();
static CSHARP_BLOCK_NAMESPACE_REGEX: OnceLock<Regex> = OnceLock::new();
static CSHARP_USING_REGEX: OnceLock<Regex> = OnceLock::new();
static CSHARP_METHOD_REGEX: OnceLock<Regex> = OnceLock::new();
static CSHARP_REFERENCE_REGEX: OnceLock<Regex> = OnceLock::new();
static CSHARP_REFERENCE_KEYWORDS: OnceLock<HashSet<&'static str>> = OnceLock::new();

pub(super) fn csharp_file_namespace_regex() -> &'static Regex {
    CSHARP_FILE_NAMESPACE_REGEX.get_or_init(|| {
        Regex::new(r"(?m)^\s*namespace\s+([A-Za-z_][A-Za-z0-9_.]*)\s*;").expect("valid regex")
    })
}

fn csharp_block_namespace_regex() -> &'static Regex {
    CSHARP_BLOCK_NAMESPACE_REGEX.get_or_init(|| {
        Regex::new(r"(?m)^\s*namespace\s+([A-Za-z_][A-Za-z0-9_.]*)\s*\{").expect("valid regex")
    })
}

fn csharp_using_regex() -> &'static Regex {
    CSHARP_USING_REGEX.get_or_init(|| {
        Regex::new(r"(?m)^\s*(?:global\s+)?using\s+(?:static\s+)?(?:[A-Za-z_][A-Za-z0-9_]*\s*=\s*)?([A-Za-z_][A-Za-z0-9_.]*)\s*;")
            .expect("valid regex")
    })
}

fn csharp_method_regex() -> &'static Regex {
    CSHARP_METHOD_REGEX.get_or_init(|| {
        Regex::new(r"(?:public|internal|private|protected)\s+(?:(?:static|async|virtual|override|new|partial|extern|unsafe|sealed|abstract)\s+)*[\w.<>,\[\]?]+\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(")
            .expect("valid regex")
    })
}

pub(super) fn csharp_reference_regex() -> &'static Regex {
    CSHARP_REFERENCE_REGEX
        .get_or_init(|| Regex::new(r"@?\b[\p{L}_][\p{L}\p{N}_]*\b").expect("valid regex"))
}

fn sorted_unique<I>(values: I) -> Vec<String>
where
    I: IntoIterator<Item = String>,
{
    let mut out: Vec<String> = values.into_iter().collect();
    out.sort();
    out.dedup();
    out
}
