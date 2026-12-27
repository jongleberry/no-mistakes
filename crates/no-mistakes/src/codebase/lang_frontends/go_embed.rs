//! Only compiler directives attached to package variables can embed files.
use regex::Regex;
use std::sync::LazyLock;
use tree_sitter::{Node, Tree};

pub(super) fn patterns(tree: &Tree, source: &str) -> Vec<String> {
    if !source.contains("//go:embed") {
        return Vec::new();
    }
    let mut patterns = Vec::new();
    let mut imported = false;
    let root = tree.root_node();
    for node in root.named_children(&mut root.walk()) {
        match node.kind() {
            "import_declaration" => imported |= imports_embed(node, source),
            "var_declaration" if imported => {
                variables(node, source, &mut patterns);
            }
            _ => {}
        }
    }
    patterns
}

fn variables(node: Node<'_>, source: &str, patterns: &mut Vec<String>) {
    for child in node.named_children(&mut node.walk()) {
        match child.kind() {
            "var_spec" if node.kind() == "var_declaration" => collect(node, source, patterns),
            "var_spec" => collect(child, source, patterns),
            "var_spec_list" => variables(child, source, patterns),
            _ => {}
        }
    }
}

fn imports_embed(node: Node<'_>, source: &str) -> bool {
    if let Some(path) = node.child_by_field_name("path") {
        return unquote(&source[path.byte_range()]).as_deref() == Some("embed");
    }
    node.named_children(&mut node.walk())
        .any(|child| imports_embed(child, source))
}

fn collect(mut node: Node<'_>, source: &str, patterns: &mut Vec<String>) {
    while let Some(comment) = node.prev_named_sibling().filter(|n| n.kind() == "comment") {
        node = comment;
        let Some(args) = source[comment.byte_range()].strip_prefix("//go:embed") else {
            continue;
        };
        let before = &source[..comment.start_byte()];
        let prefix = before.rsplit_once('\n').map_or(before, |(_, tail)| tail);
        if prefix.trim().is_empty() && args.starts_with([' ', '\t']) {
            patterns.extend(arguments(args).unwrap_or_default());
        }
    }
}

fn arguments(mut args: &str) -> Option<Vec<String>> {
    static ARG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"^(?:"(?:\\.|[^"\\])*"|\x60[^\x60]*\x60|[^"\x60\s]\S*)"#).unwrap()
    });
    let mut values = Vec::new();
    while !args.trim_start().is_empty() {
        args = args.trim_start();
        let token = ARG.find(args)?.as_str();
        values.push(unquote(token)?);
        args = &args[token.len()..];
        if !args.is_empty() && !args.starts_with(char::is_whitespace) {
            return None;
        }
    }
    Some(values)
}

// Go quoted strings allow byte escapes in addition to Unicode escapes.
// Decode bytes together so a multibyte file name survives a sequence of escapes.
pub(super) fn unquote(token: &str) -> Option<String> {
    if !token.starts_with('"') {
        return Some(token.trim_matches('\x60').to_owned());
    }
    static PART: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"[^\\]+|\\(?:x[\da-fA-F]{2}|[0-7]{3}|u[\da-fA-F]{4}|U[\da-fA-F]{8}|.)"#)
            .unwrap()
    });
    let mut bytes = Vec::new();
    let inner = token.strip_prefix('"')?.strip_suffix('"')?;
    for part in PART.find_iter(inner) {
        let text = part.as_str();
        match text.strip_prefix('\\') {
            None => bytes.extend_from_slice(text.as_bytes()),
            Some("\\") => bytes.push(b'\\'),
            Some(value) if value.starts_with('x') => {
                bytes.push(u8::from_str_radix(&value[1..], 16).ok()?);
            }
            Some(value) if value.starts_with(['u', 'U']) => {
                let ch = char::from_u32(u32::from_str_radix(&value[1..], 16).ok()?)?;
                bytes.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
            }
            // Runtime filenames can contain characters forbidden by go:embed.
            Some("a") => bytes.push(7),
            Some("b") => bytes.push(8),
            Some("f") => bytes.push(12),
            Some("n") => bytes.push(b'\n'),
            Some("r") => bytes.push(b'\r'),
            Some("t") => bytes.push(b'\t'),
            Some("v") => bytes.push(11),
            Some("\"") => bytes.push(b'"'),
            Some(value) => bytes.push(u8::from_str_radix(value, 8).ok()?),
        }
    }
    String::from_utf8(bytes).ok()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[test]
fn runtime_paths_keep_escaped_filename_characters() {
    let path = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/native-runtime-reads/escapes.txt"
    ));
    assert_eq!(
        unquote(path.trim()).as_deref(),
        Some("a\tb\r\n\x07\x08\x0c\x0b\".txt")
    );
}
