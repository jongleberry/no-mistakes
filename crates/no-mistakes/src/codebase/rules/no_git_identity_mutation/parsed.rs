//! Matches found by reading shell text with the grammar: a whole shell file,
//! or the `run` steps of a workflow or composite action.

use super::commands::identity_writes;
use super::scan::text_matches;
use super::{is_read_only_config_match, Regex};
use no_mistakes_actions_engine::shell_commands::{parse_script, run_steps, Script};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Parsed {
    /// Byte ranges of the file that were read as shell.
    pub(super) spans: Vec<Range<usize>>,
    /// Byte offset of each identity write in the file.
    pub(super) offsets: Vec<usize>,
}

/// The array and helper expressions also count in shell text, for example inside
/// `node -e`.
pub(super) fn parse(content: &str, yaml: bool, patterns: &[Regex; 3]) -> Parsed {
    let mut parsed = Parsed::default();
    // Every form names both, so most files need no parse.
    if !content.contains("git") || !content.contains("user.") {
        return parsed;
    }
    if !yaml {
        if let Some(script) = parse_script(content) {
            parsed.offsets = offsets(content, &script, patterns);
            parsed.spans.push(0..content.len());
        }
        return parsed;
    }
    for step in run_steps(content) {
        let Some(script) = parse_script(&step.script) else {
            continue;
        };
        for offset in offsets(&step.text, &script, patterns) {
            parsed
                .offsets
                .push(source_offset(content, &step.span, &step.text, offset));
        }
        parsed.spans.push(step.span);
    }
    parsed
}

fn offsets(text: &str, script: &Script, patterns: &[Regex; 3]) -> Vec<usize> {
    let (mut offsets, reported) = identity_writes(script);
    let [shell, calls @ ..] = patterns;
    // A nested script that does not parse is matched as text on its own.
    for unread in &script.unread {
        if unread.parent.is_some_and(|parent| reported[parent]) {
            continue;
        }
        let value = &unread.value;
        let found = text_matches(std::slice::from_ref(shell), &value.text);
        offsets.extend(found.map(|at| value.offset(at)));
    }
    for pattern in calls {
        for found in pattern.find_iter(text) {
            let at = found.start() + found.as_str().find("git").unwrap_or(0);
            if !is_read_only_config_match(found.as_str()) && !is_text(text, script, at) {
                offsets.push(at);
            }
        }
    }
    offsets
}

/// Whether `at` is in a comment or in what `echo` or `printf` prints.
fn is_text(text: &str, script: &Script, at: usize) -> bool {
    let line_start = text[..at].rfind('\n').map_or(0, |end| end + 1);
    if text[line_start..].trim_start().starts_with('#') {
        return true;
    }
    if script.comments.iter().any(|range| range.contains(&at)) {
        return true;
    }
    script
        .commands
        .iter()
        .filter_map(|command| Some((command, command.range.as_ref()?)))
        .filter(|(_, range)| range.contains(&at))
        .min_by_key(|(_, range)| range.len())
        .is_some_and(|(command, _)| command.prints_arguments())
}

/// YAML folds and escapes a script, but keeps each `git` in it in order.
fn source_offset(content: &str, span: &Range<usize>, text: &str, offset: usize) -> usize {
    let before = &text.as_bytes()[..offset.min(text.len())];
    let earlier = before.windows(3).filter(|window| *window == b"git").count();
    content[span.clone()]
        .match_indices("git")
        .nth(earlier)
        .map_or(span.start, |(at, _)| span.start + at)
}
