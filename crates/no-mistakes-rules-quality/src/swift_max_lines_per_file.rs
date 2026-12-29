use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::unanalyzable_source;
use no_mistakes_rule_kernel::syntax::{has_syntax_error, SWIFT_PARSE_FAILURE};
use std::path::Path;
use tree_sitter::{Parser, Tree};

pub const RULE_ID: &str = "swift-max-lines-per-file";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwiftSyntaxError;

impl std::fmt::Display for SwiftSyntaxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(SWIFT_PARSE_FAILURE)
    }
}

/// Count non-blank, non-comment code lines in valid Swift source using `tree-sitter-swift`.
///
/// String, multiline string, extended raw string, and regex literal contents count as code
/// lines unless a line is entirely blank. Nested block comments, doc comments, and line
/// comments are ignored, while comments inside string interpolations are stripped via the AST.
pub fn count_code_lines(source: &str) -> Result<usize, SwiftSyntaxError> {
    let source = source.strip_prefix('\u{FEFF}').unwrap_or(source);
    if source.is_empty() {
        return Ok(0);
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .expect("compatible Swift grammar");
    let Some(tree) = parser
        .parse(source, None)
        .filter(|tree| !has_syntax_error(tree.root_node()))
    else {
        return Err(SwiftSyntaxError);
    };
    let comments = collect_comment_ranges(source, &tree)?;
    Ok(count_lines_outside_comments(source, &comments))
}

pub fn evaluate(root: &Path, path: &Path, content: &str, limit: usize) -> Option<RuleFinding> {
    match count_code_lines(content) {
        Ok(code_lines) if code_lines <= limit => None,
        Ok(code_lines) => Some(RuleFinding {
            causes: Vec::new(),
            rule: RULE_ID.to_string(),
            file: relative_slash_path(root, path),
            line: 1,
            message: format!(
                "{code_lines} code lines (max {limit}) - split into smaller types or files"
            ),
            import: None,
            target: None,
            uncovered_lines: Vec::new(),
        }),
        Err(error) => Some(unanalyzable_source(root, path, RULE_ID, error)),
    }
}

fn collect_comment_ranges(
    source: &str,
    tree: &Tree,
) -> Result<Vec<(usize, usize)>, SwiftSyntaxError> {
    let mut ranges = Vec::new();
    let mut cursor = tree.walk();
    let mut descended = true;
    loop {
        if descended {
            let node = cursor.node();
            if matches!(node.kind(), "comment" | "multiline_comment") {
                if !is_literal_text(node) {
                    ranges.push((node.start_byte(), node.end_byte()));
                }
            } else if node.kind() == "custom_operator" {
                let text = &source[node.byte_range()];
                if text.contains("/*") || text.contains("*/") || text.contains("//") {
                    return Err(SwiftSyntaxError);
                }
            } else if cursor.goto_first_child() {
                continue;
            }
        }
        if cursor.goto_next_sibling() {
            descended = true;
        } else if cursor.goto_parent() {
            descended = false;
        } else {
            break;
        }
    }
    Ok(ranges)
}

// Swift's grammar can emit block comments as extras at the start of a
// multiline string segment. Inside interpolation, comments can follow
// the opener, an argument, or a comma. Literal commas are string text.
fn is_literal_text(node: tree_sitter::Node<'_>) -> bool {
    if node
        .parent()
        .is_none_or(|p| p.kind() != "multi_line_string_literal")
    {
        return false;
    }
    std::iter::successors(node.prev_sibling(), |n| n.prev_sibling())
        .find(|n| !n.is_extra())
        .is_some_and(|n| !matches!(n.kind(), "\\(" | "," | "interpolated_expression"))
}

fn count_lines_outside_comments(source: &str, comments: &[(usize, usize)]) -> usize {
    let bytes = source.as_bytes();
    let mut count = 0;
    let mut comment_idx = 0;
    let mut line_start = 0;
    while line_start < bytes.len() {
        let line_end = bytes[line_start..]
            .iter()
            .position(|&byte| byte == b'\n')
            .map_or(bytes.len(), |offset| line_start + offset);
        while comment_idx < comments.len() && comments[comment_idx].1 <= line_start {
            comment_idx += 1;
        }
        if line_has_code(source, line_start, line_end, comments, &mut comment_idx) {
            count += 1;
        }
        line_start = line_end + 1;
    }
    count
}

fn line_has_code(
    source: &str,
    line_start: usize,
    line_end: usize,
    comments: &[(usize, usize)],
    comment_idx: &mut usize,
) -> bool {
    let mut pos = line_start;
    while *comment_idx < comments.len() && comments[*comment_idx].0 < line_end {
        let (comment_start, comment_end) = comments[*comment_idx];
        if comment_start > pos && has_non_whitespace(&source[pos..comment_start]) {
            return true;
        }
        pos = comment_end.min(line_end);
        if comment_end <= line_end {
            *comment_idx += 1;
        } else {
            return false;
        }
    }
    pos < line_end && has_non_whitespace(&source[pos..line_end])
}

fn has_non_whitespace(slice: &str) -> bool {
    slice.chars().any(|ch| !ch.is_whitespace())
}

#[cfg(test)]
mod tests;
