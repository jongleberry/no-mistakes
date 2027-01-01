mod arguments;
mod bindings;
mod constants;
mod dependencies;
mod edits;
mod expand;
mod gaps;
mod helpers;
mod literal_helpers;
mod merge;
mod names;
mod packages;
mod parser;
mod products;
mod read;
mod references;
mod requirements;
mod written;
use super::scanner::{find_label_colon, find_matching_delimiter, read_quoted_string, Scanner};
use super::source::parse_tree;
use bindings::has_static_bindings;
pub(super) use expand::expand_manifest;
pub(crate) use gaps::ManifestGap;
pub(super) use merge::targets_by_name;
pub(super) use packages::{parse_local_package_bindings, parse_local_package_paths};
use parser::target_calls;
pub(super) use products::{has_unread_products, parse_manifest_products};
use read::argument_list;
pub(super) use read::parse_manifest_targets;
use requirements::is_static_package;
use tree_sitter::Tree;

/// A `.package(...)` with one of these is not a plain declaration.
const UNREAD_LABELS: [&str; 3] = ["requirement:", "condition:", "platforms:"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum SwiftManifestDiagnostic {
    UnsupportedDynamicDeclaration,
}

/// Classify a `Package.swift` delta without treating formatting as a dependency
/// change. Only static package declarations and static target/product/plugin
/// bindings are removed from the compared projection; every other manifest field
/// remains structural configuration and therefore stays broad.
#[doc(hidden)]
pub fn dependency_only_manifest_change(
    before: &str,
    after: &str,
) -> Result<bool, SwiftManifestDiagnostic> {
    Ok(manifest_projection(before)? == manifest_projection(after)?
        && normalize_manifest(before) != normalize_manifest(after))
}

#[doc(hidden)]
pub fn formatting_only_manifest_change(before: &str, after: &str) -> bool {
    normalize_manifest(before) == normalize_manifest(after)
}

fn normalize_manifest(source: &str) -> String {
    let mut normalized = String::new();
    if let Some(version) = tools_version_directive(source) {
        normalized.push_str("swift-tools-version:");
        normalized.push_str(&version);
        normalized.push('\n');
    }
    let mut scanner = Scanner::new(source);
    while let Some(index) = scanner.next_code_index() {
        let ch = source[index..]
            .chars()
            .next()
            .expect("scanner indices are character boundaries");
        if ch == '"' {
            if let Some((_, end)) = read_quoted_string(source, index) {
                normalized.push_str(&source[index..end]);
            } else {
                normalized.push_str(&source[index..]);
                break;
            }
        } else if !ch.is_whitespace() {
            normalized.push(ch);
        }
    }
    normalized
}

fn tools_version_directive(source: &str) -> Option<String> {
    source.lines().next().and_then(|line| {
        let line = line.trim();
        let version = line
            .strip_prefix("//")?
            .trim_start()
            .strip_prefix("swift-tools-version:")?
            .trim();
        (!version.is_empty()).then(|| version.to_string())
    })
}

fn manifest_projection(source: &str) -> Result<String, SwiftManifestDiagnostic> {
    let tree = parse_tree(source);
    let mut ignored = package_declaration_ranges(&tree, source)?;
    for call in target_calls(source) {
        for label in ["dependencies", "plugins"] {
            if let Some((start, end, _)) = labeled_array_range(call.body, label) {
                let body_offset = call.body.as_ptr() as usize - source.as_ptr() as usize;
                let (start, end) = (body_offset + start, body_offset + end);
                if !has_static_bindings(&tree, source, start..end) {
                    return Err(SwiftManifestDiagnostic::UnsupportedDynamicDeclaration);
                }
                ignored.push((start, end));
            }
        }
    }
    ignored.sort_unstable();
    let mut projection = String::new();
    let mut cursor = 0;
    for (start, end) in ignored {
        if start < cursor {
            continue;
        }
        projection.push_str(&normalize_manifest(&source[cursor..start]));
        cursor = end;
    }
    projection.push_str(&normalize_manifest(&source[cursor..]));
    Ok(projection)
}

fn package_declaration_ranges(
    tree: &Tree,
    source: &str,
) -> Result<Vec<(usize, usize)>, SwiftManifestDiagnostic> {
    let mut ranges = Vec::new();
    let mut scanner = Scanner::new(source);
    while let Some(index) = scanner.next_code_index() {
        if !source[index..].starts_with(".package(") {
            continue;
        }
        let open = index + ".package".len();
        let close = find_matching_delimiter(source, open, '(', ')')
            .ok_or(SwiftManifestDiagnostic::UnsupportedDynamicDeclaration)?;
        let body = &source[open + 1..close];
        let is_static =
            argument_list(tree, open).is_some_and(|list| is_static_package(list, source));
        if !is_static || UNREAD_LABELS.iter().any(|label| body.contains(label)) {
            return Err(SwiftManifestDiagnostic::UnsupportedDynamicDeclaration);
        }
        ranges.push((index, close + 1));
        scanner.skip_to(close + 1);
    }
    Ok(ranges)
}

fn labeled_array_range<'a>(body: &'a str, label: &str) -> Option<(usize, usize, &'a str)> {
    let colon = find_label_colon(body, label)?;
    let start = body[colon + 1..]
        .char_indices()
        .find_map(|(offset, ch)| (!ch.is_whitespace()).then_some(colon + 1 + offset))?;
    (body[start..].starts_with('[')).then_some(())?;
    let end = find_matching_delimiter(body, start, '[', ']')?;
    Some((start, end + 1, &body[start + 1..end]))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
