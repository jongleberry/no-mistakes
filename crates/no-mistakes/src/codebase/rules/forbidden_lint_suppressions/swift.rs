use super::Suppression;
use tree_sitter::Parser;

const SWIFTLINT_DIRECTIVES: [&str; 4] = [
    "swiftlint:disable:this",
    "swiftlint:disable:next",
    "swiftlint:disable:previous",
    "swiftlint:disable",
];

pub(super) fn is_swift_source(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("swift"))
}

pub(super) fn collect(source: &str) -> (Vec<Suppression>, Option<String>) {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .expect("compatible Swift grammar");
    let Some(tree) = parser.parse(source, None) else {
        return (Vec::new(), Some("failed to parse Swift file".to_string()));
    };
    let parse_error = tree
        .root_node()
        .has_error()
        .then(|| "incomplete or invalid Swift syntax tree".to_string());
    let mut out = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "comment" => {
                if let Some(raw) = source.get(node.byte_range()) {
                    let body = raw.strip_prefix("//").unwrap_or(raw);
                    if let Some(item) = parse_line(body, node.start_position().row + 1) {
                        out.push(item);
                    }
                }
            }
            "multiline_comment" => {
                if let Some(raw) = source.get(node.byte_range()) {
                    let inner = raw
                        .strip_prefix("/*")
                        .and_then(|s| s.strip_suffix("*/"))
                        .unwrap_or(raw);
                    let start_line = node.start_position().row + 1;
                    for (idx, line) in inner.split('\n').enumerate() {
                        let cleaned = if idx == 0 {
                            line.trim()
                        } else {
                            let trimmed = line.trim();
                            trimmed
                                .strip_prefix('*')
                                .map_or(trimmed, str::trim_start)
                        };
                        if let Some(item) = parse_line(cleaned, start_line + idx) {
                            out.push(item);
                        }
                    }
                }
            }
            _ => {
                let mut cursor = node.walk();
                let children: Vec<_> = node.children(&mut cursor).collect();
                for child in children.into_iter().rev() {
                    stack.push(child);
                }
            }
        }
    }
    out.sort_by(|left, right| (left.line, &left.directive).cmp(&(right.line, &right.directive)));
    (out, parse_error)
}

fn parse_line(text: &str, line: usize) -> Option<Suppression> {
    let text = text.trim_start();
    let directive = SWIFTLINT_DIRECTIVES.into_iter().find(|name| {
        text.strip_prefix(name)
            .is_some_and(|tail| tail.is_empty() || tail.starts_with(char::is_whitespace))
    })?;
    let tail = text.strip_prefix(directive)?;
    let rules_part = strip_swiftlint_reason(tail);
    let mut rules: Vec<String> = rules_part
        .split_whitespace()
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect();
    rules.sort();
    rules.dedup();
    Some(Suppression {
        directive: directive.to_string(),
        rules,
        oxlint_rules: Vec::new(),
        line,
    })
}

fn strip_swiftlint_reason(text: &str) -> &str {
    // Strip trailing `//` comment or whitespace-delimited `-` / `--` reason marker.
    let text = text.split_once("//").map_or(text, |(head, _)| head);
    for (at, ch) in text.char_indices() {
        if !ch.is_whitespace() {
            continue;
        }
        let tail = &text[at + ch.len_utf8()..];
        let hyphens = tail.bytes().take_while(|b| *b == b'-').count();
        if hyphens >= 1 && tail[hyphens..].starts_with(char::is_whitespace) {
            return &text[..at];
        }
    }
    text
}
