use crate::codebase::lang_frontends::source_text::{read_or_record, SourceLanguage};
use crate::codebase::ts_source::SourceStore;
use std::path::Path;

const KEY: &str = "junit.jupiter.extensions.autodetection.enabled";

pub(super) fn candidate(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|n| n.to_str()),
        Some("junit-platform.properties" | "pom.xml" | "build.gradle" | "build.gradle.kts")
    )
}

pub(super) fn enabled(sources: &SourceStore, paths: &[&Path]) -> bool {
    let mut properties = false;
    let mut build = None;
    for path in paths {
        let Some(source) = read_or_record(path, SourceLanguage::Java, sources) else {
            continue;
        };
        if path.ends_with("junit-platform.properties") {
            properties |= java_properties::read(source.as_bytes())
                .ok()
                .and_then(|map| map.get(KEY).map(|s| s.trim().eq_ignore_ascii_case("true")))
                .unwrap_or_default();
        } else if source.contains(KEY) {
            let value = if path.ends_with("pom.xml") {
                maven(&source)
            } else {
                gradle(&source, path.ends_with("build.gradle.kts"))
            };
            if let Some(enabled) = value {
                build = Some(enabled || build.unwrap_or_default());
            }
        }
    }
    build.unwrap_or(properties)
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
    let mut value = None;
    loop {
        let node = cursor.node();
        if matches!(
            node.kind(),
            "call_expression" | "method_invocation" | "command_chain"
        ) {
            if let Some(setting) = literal_setting(&source[node.byte_range()]) {
                value = Some(setting);
            }
        }
        if !cursor.goto_first_child() {
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return value;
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
