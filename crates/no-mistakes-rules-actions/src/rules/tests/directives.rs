// no-mistakes-disable-file test-correspondence: shared test harness for rules:: unit tests

use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::{
    retain_unsuppressed_with_index, DisableDirective, SuppressionIndex,
};

pub(crate) struct SimpleDirectiveIndex {
    source: String,
}

impl SimpleDirectiveIndex {
    pub(crate) fn new(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
        }
    }
}

pub(crate) fn has_disable_file_comment(source: &str, rule_id: &str) -> bool {
    let trimmed = source.trim_start_matches('\u{feff}');
    for line in trimmed.lines() {
        let stripped = line.trim_start();
        if stripped.is_empty() {
            continue;
        }
        if let Some(body) = comment_body(stripped) {
            if let Some(rest) = body.strip_prefix("no-mistakes-disable-file") {
                if delimiter_ok(rest) && rule_part_matches(rest.trim(), rule_id) {
                    return true;
                }
            }
            continue;
        }
        break;
    }
    false
}

pub(crate) fn suppress_with_source(findings: &mut Vec<RuleFinding>, source: &str) {
    let index = SimpleDirectiveIndex::new(source);
    retain_unsuppressed_with_index(findings, &index);
}

impl SuppressionIndex for SimpleDirectiveIndex {
    fn matching(&self, rule: &str, line: Option<u32>, _: bool) -> Option<DisableDirective> {
        let trimmed = self.source.trim_start_matches('\u{feff}');
        for (idx, text) in trimmed.lines().enumerate() {
            let dir_line = (idx + 1) as u32;
            if let Some(body) = comment_body(text.trim_start()) {
                if let Some(rest) = body.strip_prefix("no-mistakes-disable-file") {
                    if delimiter_ok(rest) && rule_part_matches(rest.trim(), rule) {
                        return Some(DisableDirective::File { line: dir_line });
                    }
                }
            } else if !text.trim().is_empty() {
                break;
            }
        }
        let target_line = line?;
        if target_line == 0 {
            return None;
        }
        if target_line > 1 {
            if let Some(prev) = trimmed.lines().nth((target_line - 2) as usize) {
                if let Some(body) = comment_body(prev.trim_start()) {
                    if let Some(rest) = body.strip_prefix("no-mistakes-disable-next-line") {
                        if delimiter_ok(rest) && rule_part_matches(rest.trim(), rule) {
                            return Some(DisableDirective::NextLine {
                                line: target_line - 1,
                            });
                        }
                    }
                }
            }
        }
        if let Some(curr) = trimmed.lines().nth((target_line - 1) as usize) {
            if let Some(body) = trailing_comment_after_hash(curr) {
                if let Some(rest) = body.strip_prefix("no-mistakes-disable-line") {
                    if delimiter_ok(rest) && rule_part_matches(rest.trim(), rule) {
                        return Some(DisableDirective::Line { line: target_line });
                    }
                }
            }
        }
        None
    }
}

fn comment_body(trimmed_start: &str) -> Option<&str> {
    if let Some(rest) = trimmed_start.strip_prefix('#') {
        return Some(rest.trim());
    }
    if let Some(rest) = trimmed_start.strip_prefix("//") {
        return Some(rest.trim());
    }
    None
}

fn trailing_comment_after_hash(line: &str) -> Option<&str> {
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_double {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_double = false;
            }
        } else if in_single {
            if ch == '\'' {
                in_single = false;
            }
        } else {
            match ch {
                '"' => in_double = true,
                '\'' => in_single = true,
                '#' => return Some(line[idx + 1..].trim()),
                _ => {}
            }
        }
    }
    None
}

fn delimiter_ok(rest: &str) -> bool {
    rest.is_empty() || rest.starts_with(|ch: char| ch.is_whitespace() || ch == ':' || ch == '-')
}

fn rule_part_matches(part: &str, rule_id: &str) -> bool {
    let before_comment = part.split_once("--").map_or(part, |(before, _)| before);
    let head = before_comment
        .split_once(':')
        .map_or(before_comment, |(before, _)| before)
        .trim();
    if head.is_empty() {
        return true;
    }
    head.split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter(|token| !token.is_empty())
        .any(|token| token == rule_id || token == "*")
}
