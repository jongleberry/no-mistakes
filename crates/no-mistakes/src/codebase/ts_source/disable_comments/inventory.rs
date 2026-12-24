use super::host::HostDirective;
use super::{comment_body, line_comment_start, DisableDirective, LineCommentScanState};
use std::ops::Range;

/// A supported directive and its single canonical rule identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedDisableDirective {
    pub rule: String,
    pub directive: DisableDirective,
}

/// Line-scanned directives of text that no host grammar covers.
#[doc(hidden)]
pub fn disable_directives(source: &str, track_quotes: bool) -> Vec<NamedDisableDirective> {
    if !source.contains("no-mistakes-disable-") {
        return Vec::new();
    }
    let start = source.len() - source.trim_start_matches('\u{FEFF}').len();
    text_directives(source, start..source.len(), 1, track_quotes)
        .map(|item| item.named())
        .collect()
}

/// Scans `range`, whose first line is `first_line` of `source`. Strings and block
/// comments create nothing, and neither does a directive that cannot take effect:
/// without a grammar it may not be a comment at all.
pub(super) fn text_directives(
    source: &str,
    range: Range<usize>,
    first_line: u32,
    track_quotes: bool,
) -> impl Iterator<Item = HostDirective> + '_ {
    let mut state = LineCommentScanState {
        track_quotes,
        ..Default::default()
    };
    let base = range.start;
    let mut offset = base;
    source[range]
        .split_inclusive('\n')
        .enumerate()
        .filter_map(move |(index, raw)| {
            let start = offset;
            offset += raw.len();
            let line = raw
                .strip_suffix('\n')
                .map_or(raw, |line| line.strip_suffix('\r').unwrap_or(line));
            let (comment, kind) = line_comment_start(line, &mut state)?;
            let (suffix, part) = comment_body(line, comment, kind)
                .strip_prefix("no-mistakes-disable-")?
                .split_once(' ')?;
            let part = part.trim();
            let rule = super::named_rule(part);
            if rule.is_empty() {
                return None;
            }
            let number = first_line + index as u32;
            let directive = match suffix {
                "line" => DisableDirective::Line { line: number },
                "next-line" => {
                    // A region can start in the middle of a physical line.
                    let physical = source[..start].rfind('\n').map_or(0, |at| at + 1);
                    let before = source[physical..start].trim_start_matches('\u{FEFF}');
                    before.trim().is_empty().then_some(())?;
                    super::directives::leading_next_line_rule_part(line, comment)?;
                    DisableDirective::NextLine { line: number }
                }
                "file" => {
                    super::disable_file_directive_line_at(source, rule, Some(number))?;
                    DisableDirective::File { line: number }
                }
                _ => return None,
            };
            Some(HostDirective {
                rule: rule.into(),
                reason: super::rule_reason(part, rule).map(Into::into),
                directive,
                misplaced: None,
                audited: true,
            })
        })
}
