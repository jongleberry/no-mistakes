use crate::codebase::lang_frontends::declaration_lines::unzip_declaration_records;
use std::path::Path;

mod aliases;
mod extract;
mod patterns;
mod test_declarations;
use extract::{extract_declarations, extract_references};
#[cfg(test)]
use patterns::{
    swift_declaration_regex, swift_function_regex, swift_property_regex, swift_reference_keywords,
    swift_reference_regex,
};
use patterns::{swift_endpoint_path_regex, swift_import_regex, swift_interpolation_regex};

use super::SwiftFileFacts;

pub(super) fn parse_swift_file_with_sources(
    path: &Path,
    target: Option<(String, bool)>,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> Option<SwiftFileFacts> {
    let source = crate::codebase::ts_source::SourceStore::read_optional(sources, path)?;
    let stripped = strip_comments(&source);
    let code_mask = crate::codebase::rules::swift_code_mask(&source);
    let records = extract_declarations(&crate::codebase::rules::swift_declaration_mask(&source));
    let (declarations, declaration_lines, declaration_kinds) = unzip_declaration_records(records);
    let test_target = target.as_ref().is_some_and(|(_, test)| *test);
    let mut file = SwiftFileFacts {
        path: path.to_path_buf(),
        target: target.map(|(name, _)| name),
        imports: extract_imports(&stripped),
        declarations,
        declaration_lines,
        declaration_kinds,
        references: extract_references(&code_mask),
        endpoint_paths: extract_endpoint_paths(&stripped),
        ..Default::default()
    };
    if test_target || source.contains("typealias") {
        file.is_support = test_declarations::collect(&source, &mut file, test_target);
    }
    Some(file)
}

pub(super) use aliases::retain_shadowed_tests;

fn strip_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut chars = source.char_indices().peekable();
    while let Some((_, ch)) = chars.next() {
        if ch == '"' {
            out.push(ch);
            copy_string(&mut chars, &mut out);
            continue;
        }
        if ch == '/' && chars.peek().is_some_and(|(_, next)| *next == '/') {
            chars.next();
            out.push(' ');
            out.push(' ');
            for (_, comment_ch) in chars.by_ref() {
                if comment_ch == '\n' {
                    out.push('\n');
                    break;
                }
                out.push(' ');
            }
            continue;
        }
        if ch == '/' && chars.peek().is_some_and(|(_, next)| *next == '*') {
            chars.next();
            out.push(' ');
            out.push(' ');
            let mut previous = '\0';
            for (_, comment_ch) in chars.by_ref() {
                if comment_ch == '\n' {
                    out.push('\n');
                } else {
                    out.push(' ');
                }
                if previous == '*' && comment_ch == '/' {
                    break;
                }
                previous = comment_ch;
            }
            continue;
        }
        out.push(ch);
    }
    out
}

fn copy_string(chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>, out: &mut String) {
    let mut escaped = false;
    for (_, ch) in chars.by_ref() {
        out.push(ch);
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            break;
        }
    }
}

fn extract_imports(source: &str) -> Vec<String> {
    sorted_unique(
        swift_import_regex()
            .captures_iter(source)
            .filter_map(|cap| cap.get(1).map(|m| m.as_str().to_string())),
    )
}

fn extract_endpoint_paths(source: &str) -> Vec<String> {
    sorted_unique(
        swift_endpoint_path_regex()
            .captures_iter(source)
            .filter_map(|cap| cap.get(1).map(|m| swift_path_pattern(m.as_str()))),
    )
}

fn swift_path_pattern(path: &str) -> String {
    swift_interpolation_regex()
        .replace_all(path, "*")
        .into_owned()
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
