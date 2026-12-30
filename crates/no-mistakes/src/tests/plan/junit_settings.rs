use crate::codebase::lang_frontends::source_text::{read_or_record, SourceLanguage};
use crate::codebase::ts_source::SourceStore;
use std::path::Path;

const KEY: &str = "junit.jupiter.extensions.autodetection.enabled";

pub fn read_java_source(path: &Path, sources: &SourceStore) -> Option<std::sync::Arc<str>> {
    read_or_record(path, SourceLanguage::Java, sources)
}

pub fn candidate(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|n| n.to_str()),
        Some("junit-platform.properties" | "pom.xml" | "build.gradle" | "build.gradle.kts")
    )
}

pub fn enabled(sources: &SourceStore, paths: &[&Path]) -> bool {
    // A configured root can span several independent test runtimes.
    paths.iter().any(|path| {
        let Some(source) = read_or_record(path, SourceLanguage::Java, sources) else {
            return false;
        };
        if path.ends_with("junit-platform.properties") {
            return java_properties::read(source.as_bytes())
                .ok()
                .and_then(|map| map.get(KEY).map(|s| s.trim().eq_ignore_ascii_case("true")))
                .unwrap_or_default();
        }
        if !source.contains(KEY) {
            return false;
        }
        if path.ends_with("pom.xml") {
            maven(&source) == Some(true)
        } else {
            gradle(&source, path.ends_with("build.gradle.kts")) == Some(true)
        }
    })
}

fn maven(source: &str) -> Option<bool> {
    let document = roxmltree::Document::parse(source).ok()?;
    document
        .descendants()
        .filter(|node| node.has_tag_name(KEY))
        .filter(|node| {
            node.parent()
                .is_some_and(|p| p.has_tag_name("systemPropertyVariables"))
        })
        .filter_map(|node| node.text()?.trim().parse::<bool>().ok())
        .max()
}

fn gradle(source: &str, kotlin: bool) -> Option<bool> {
    let language = if kotlin {
        tree_sitter_kotlin_ng::LANGUAGE
    } else {
        dekobon_tree_sitter_groovy::LANGUAGE
    };
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&language.into()).ok()?;
    let tree = parser.parse(source, None)?;
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        if matches!(
            node.kind(),
            "call_expression" | "method_invocation" | "command_chain"
        ) && literal_setting(&source[node.byte_range()]) == Some(true)
        {
            return Some(true);
        }
        if !cursor.goto_first_child() {
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return Some(false);
                }
            }
        }
    }
}

fn literal_setting(call: &str) -> Option<bool> {
    let args = call.strip_prefix("systemProperty")?.trim();
    let args = args
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(args);
    let (key, value) = args.split_once(',')?;
    fn literal(s: &str) -> &str {
        s.trim().trim_matches(['\'', '"'])
    }
    (literal(key) == KEY)
        .then(|| literal(value).parse().ok())
        .flatten()
}
