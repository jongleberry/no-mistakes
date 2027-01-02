use regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

pub(super) fn extract_methods(source: &str) -> Vec<String> {
    sorted_unique(
        csharp_method_regex()
            .captures_iter(source)
            .filter_map(|cap| cap.get(1).map(|m| m.as_str())),
    )
}

pub(super) fn extract_references(source: &str) -> Vec<String> {
    let keywords = csharp_reference_keywords();
    sorted_unique(
        csharp_reference_regex()
            .find_iter(source)
            .filter_map(|cap| {
                let raw = cap.as_str();
                (raw.starts_with('@') || !keywords.contains(raw))
                    .then(|| raw.trim_start_matches('@'))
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

static CSHARP_METHOD_REGEX: OnceLock<Regex> = OnceLock::new();
static CSHARP_REFERENCE_REGEX: OnceLock<Regex> = OnceLock::new();
static CSHARP_REFERENCE_KEYWORDS: OnceLock<HashSet<&'static str>> = OnceLock::new();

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

fn sorted_unique<'a, I>(values: I) -> Vec<String>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut out: Vec<_> = values.into_iter().collect();
    out.sort_unstable();
    out.dedup();
    out.into_iter().map(str::to_owned).collect()
}
