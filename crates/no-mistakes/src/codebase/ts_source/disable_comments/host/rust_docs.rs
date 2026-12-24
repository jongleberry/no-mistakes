//! Audit Rust documentation without making it an effective suppression.
use super::{DisableDirective, HostDirective, Misplacement};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};
use std::ops::Range;

pub(super) fn directives(
    source: &str,
    docs: Vec<(Range<usize>, bool)>,
) -> Vec<HostDirective> {
    let mut found = Vec::new();
    let mut group = Vec::new();
    let mut kind = None;
    let mut previous = 0;
    let mut line = 1;
    for (range, code_before) in docs {
        let inner = source.as_bytes()[range.start + 2] == b'!';
        if kind != Some(inner) || code_before {
            collect(&group, &mut found);
            group.clear();
        }
        kind = Some(inner);
        let text = &source[range.clone()];
        let block = text.starts_with("/*");
        let body = if block {
            text[3..].strip_suffix("*/").unwrap_or(&text[3..])
        } else {
            &text[3..]
        };
        line += source[previous..range.start]
            .bytes()
            .filter(|byte| *byte == b'\n')
            .count() as u32;
        for (index, body) in body.lines().enumerate() {
            let body = if block && index > 0 {
                body.trim_start().strip_prefix('*').unwrap_or(body)
            } else {
                body
            };
            group.push((line + index as u32, body));
        }
        line += text.bytes().filter(|byte| *byte == b'\n').count() as u32;
        previous = range.end;
    }
    collect(&group, &mut found);
    found
}

fn collect(lines: &[(u32, &str)], found: &mut Vec<HostDirective>) {
    if !lines
        .iter()
        .any(|(_, body)| body.contains("no-mistakes-disable-"))
    {
        return;
    }
    let markdown = lines
        .iter()
        .map(|(_, body)| *body)
        .collect::<Vec<_>>()
        .join("\n");
    let mut code = Parser::new_ext(&markdown, Options::all())
        .into_offset_iter()
        .filter_map(|(event, range)| {
            matches!(
                event,
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_)))
            )
            .then_some(range)
        })
        .peekable();
    let mut offset = 0;
    for &(line, body) in lines {
        let start = offset;
        offset += body.len() + 1;
        while code.peek().is_some_and(|range| range.end <= start) {
            code.next();
        }
        if code.peek().is_some_and(|range| range.start < offset) {
            continue;
        }
        let Some((suffix, rest)) = body
            .trim()
            .strip_prefix("no-mistakes-disable-")
            .and_then(|rest| rest.split_once(' '))
        else {
            continue;
        };
        let rule = rest
            .trim()
            .split(|ch: char| ch == ':' || ch.is_whitespace())
            .next()
            .unwrap_or("");
        if rule.is_empty() {
            continue;
        }
        let directive = match suffix {
            "file" => DisableDirective::File { line },
            "line" => DisableDirective::Line { line },
            "next-line" => DisableDirective::NextLine { line },
            _ => continue,
        };
        found.push(HostDirective {
            rule: rule.into(),
            reason: None,
            directive,
            misplaced: Some(Misplacement::RustDocumentation),
            audited: true,
        });
    }
}
