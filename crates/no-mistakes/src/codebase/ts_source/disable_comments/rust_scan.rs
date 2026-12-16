use super::super::{named_rule, DisableDirective, NamedDisableDirective};
use crate::codebase::rules::duplication::RULE_ID;
use ra_ap_rustc_lexer::{tokenize, FrontmatterAllowed, TokenKind};

/// Keep comment boundaries even when several tokens share a physical line.
/// Only code breaks a rustdoc fence group or ends the file header.
pub(super) fn directives(source: &str) -> Vec<(NamedDisableDirective, bool)> {
    let mut docs = Vec::new();
    let mut found = Vec::new();
    let preamble = source.trim_start_matches('\u{FEFF}');
    let mut offset = source.len() - preamble.len();
    if preamble.starts_with("#!") && !preamble.starts_with("#![") {
        offset += preamble.find('\n').unwrap_or(preamble.len());
    }
    let mut line = 1;
    let mut header = true;
    let mut leading = true;
    let mut code_before = false;
    for token in tokenize(&source[offset..], FrontmatterAllowed::No) {
        let end = offset + token.len as usize;
        let text = &source[offset..end];
        match token.kind {
            TokenKind::Whitespace => {}
            TokenKind::LineComment { doc_style: Some(_) }
            | TokenKind::BlockComment {
                doc_style: Some(_), ..
            } => {
                docs.push((offset..end, code_before));
                code_before = false;
            }
            TokenKind::LineComment { .. } => {
                if let Some(item) = parse(&text[2..], line, header, leading) {
                    found.push((item, false));
                }
            }
            TokenKind::BlockComment { terminated, .. } => {
                let body = &text[2..text.len() - if terminated { 2 } else { 0 }];
                for (index, part) in body.lines().enumerate() {
                    let part = if index == 0 {
                        part
                    } else {
                        part.trim_start().strip_prefix('*').unwrap_or(part)
                    };
                    // Only duplication consumes ordinary Rust block directives.
                    if let Some(item) =
                        parse(part, line + index as u32, header, leading || index > 0)
                            .filter(|item| item.rule == RULE_ID)
                    {
                        found.push((item, false));
                    }
                }
            }
            _ => {
                header = false;
                leading = false;
                code_before = true;
            }
        }
        let breaks = text.bytes().filter(|byte| *byte == b'\n').count() as u32;
        line += breaks;
        if breaks > 0 {
            leading = matches!(
                token.kind,
                TokenKind::Whitespace | TokenKind::BlockComment { .. }
            );
        }
        offset = end;
    }
    found.extend(
        super::rust_docs::directives(source, docs)
            .into_iter()
            .map(|item| (item, true)),
    );
    found
}

fn parse(body: &str, line: u32, header: bool, leading: bool) -> Option<NamedDisableDirective> {
    let (suffix, rest) = body
        .trim_start()
        .strip_prefix("no-mistakes-disable-")?
        .split_once(' ')?;
    let rule = named_rule(rest.trim());
    if rule.is_empty() {
        return None;
    }
    let directive = match suffix {
        "file" if header => DisableDirective::File { line },
        "next-line" if leading => DisableDirective::NextLine { line },
        "line" => DisableDirective::Line { line },
        _ => return None,
    };
    Some(NamedDisableDirective {
        rule: rule.to_owned(),
        directive,
    })
}
