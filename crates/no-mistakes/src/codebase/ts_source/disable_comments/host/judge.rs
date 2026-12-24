use super::{named_rule, DisableDirective, HostDirective, Misplacement, Region};
use crate::codebase::ts_source::{
    disable_file_directive_line_at, next_line_rule_part, rule_reason, text_directives,
};
use std::ops::Range;

const PREFIX: &str = "no-mistakes-disable-";

/// Turns comments into directives and says which of them can take effect.
/// `blocks_suppress` is set for JavaScript, where `{/* ... */}` is the only
/// comment that JSX children allow.
pub(super) fn judge(
    source: &str,
    regions: Vec<Region>,
    blocks_suppress: bool,
) -> Vec<HostDirective> {
    let mut found = Vec::new();
    let mut line = 1;
    let mut previous = 0;
    for region in regions {
        let (Region::Comment(range) | Region::Text { range, .. }) = &region;
        if !source[range.clone()].contains(PREFIX) {
            continue;
        }
        line += newlines(&source[previous..range.start]);
        previous = range.start;
        match region {
            Region::Comment(range) => {
                found.extend(comment(source, range, line, blocks_suppress));
            }
            Region::Text {
                range,
                audited,
                quotes,
            } => {
                found.extend(text_directives(source, range, line, quotes).map(|mut item| {
                    item.audited = audited;
                    item
                }));
            }
        }
    }
    found
}

fn newlines(text: &str) -> u32 {
    text.bytes().filter(|byte| *byte == b'\n').count() as u32
}

fn comment(
    source: &str,
    range: Range<usize>,
    line: u32,
    blocks_suppress: bool,
) -> Option<HostDirective> {
    let text = &source[range.clone()];
    let block = text.starts_with("/*");
    let body = if let Some(body) = text.strip_prefix("/*") {
        let body = body.strip_suffix("*/")?;
        // A longer block is prose or an example of the syntax.
        (!body.contains(['\n', '\r'])).then_some(body)?
    } else if let Some(body) = text.strip_prefix("<!--") {
        let body = body.strip_suffix("-->")?;
        (!body.contains('\n')).then_some(body)?
    } else {
        ["//", "--", "#"]
            .iter()
            .find_map(|prefix| text.strip_prefix(prefix))?
    };
    let (suffix, part) = body.trim().strip_prefix(PREFIX)?.split_once(' ')?;
    let part = part.trim();
    let rule = named_rule(part);
    if rule.is_empty() {
        return None;
    }
    let directive = match suffix {
        "file" => DisableDirective::File { line },
        "line" => DisableDirective::Line { line },
        "next-line" => DisableDirective::NextLine { line },
        _ => return None,
    };
    let start = source[..range.start].rfind('\n').map_or(0, |at| at + 1);
    let end = source[range.end..]
        .find('\n')
        .map_or(source.len(), |at| range.end + at);
    let before = source[start..range.start]
        .trim_start_matches('\u{FEFF}')
        .trim();
    let misplaced = match suffix {
        _ if block && !(blocks_suppress && suffix != "file") => Some(Misplacement::BlockComment),
        _ if text.starts_with("--") && !body.starts_with(char::is_whitespace) => {
            Some(Misplacement::MissingSpace)
        }
        "file" => disable_file_directive_line_at(source, rule, Some(line))
            .is_none()
            .then_some(Misplacement::AfterCode),
        "next-line" if block => {
            (!matches!(before, "" | "{")).then_some(Misplacement::NextLineAfterCode)
        }
        "next-line" => {
            let physical = source[start..end].trim_start_matches('\u{FEFF}');
            next_line_rule_part(physical)
                .is_none()
                .then_some(Misplacement::NextLineAfterCode)
        }
        _ => None,
    };
    Some(HostDirective {
        rule: rule.into(),
        reason: rule_reason(part, rule).map(Into::into),
        directive,
        misplaced,
        audited: true,
    })
}
