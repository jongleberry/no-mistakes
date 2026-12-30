use super::{DisableDirective, HostDirective, Misplacement};
use crate::codebase::rules::{disable_directive_audit::known_rule, duplication::RULE_ID};
use ra_ap_rustc_lexer::{tokenize, FrontmatterAllowed, TokenKind};

#[path = "rust_docs.rs"]
mod docs;

/// Keep comment boundaries even when several tokens share a physical line.
/// Only code breaks a rustdoc fence group or ends the file header.
pub(super) fn directives(source: &str) -> Vec<HostDirective> {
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
                found.extend(parse(&text[2..], line, header, leading).into_iter().flatten());
            }
            TokenKind::BlockComment { terminated, .. } => {
                let body = &text[2..text.len() - if terminated { 2 } else { 0 }];
                let long = body.contains('\n');
                for (index, part) in body.lines().enumerate() {
                    let items = block_directive(part, index, line, header, leading);
                    let items = items.into_iter().flatten();
                    found.extend(items.filter_map(|item| judge_block(item, long)));
                }
            }
            _ => {
                header = false;
                code_before = true;
            }
        }
        let breaks = text.bytes().filter(|byte| *byte == b'\n').count() as u32;
        line += breaks;
        // A next-line comment must have only whitespace before its opener.
        leading = matches!(token.kind, TokenKind::Whitespace) && (leading || breaks > 0);
        offset = end;
    }
    found.extend(docs::directives(source, docs));
    found
}

fn block_directive(
    part: &str,
    index: usize,
    line: u32,
    header: bool,
    leading: bool,
) -> Option<Vec<HostDirective>> {
    let body = if index == 0 {
        part
    } else {
        let trimmed = part.trim_start();
        let text = trimmed.strip_prefix('*').unwrap_or(trimmed).trim_start();
        // Preserve the two-byte continuation prefix required by the block grammar.
        if part.len() - text.len() < 2 {
            let mut items = parse(text, line + index as u32, header, true)?;
            items.retain(unknown_listed);
            return Some(items);
        }
        text
    };
    parse(body, line + index as u32, header, leading || index > 0)
}

/// Only duplication reads block comments. In a longer block, a directive that cannot
/// work is documentation. Unknown names stay, so a typo gets its own diagnostic.
fn judge_block(mut item: HostDirective, long: bool) -> Option<HostDirective> {
    if *item.rule != *RULE_ID && known_rule(&item.rule) {
        item.misplaced = Some(Misplacement::BlockComment);
    }
    (item.misplaced.is_none() || !long || unknown_listed(&item)).then_some(item)
}

fn unknown_listed(item: &HostDirective) -> bool {
    matches!(item.misplaced, Some(Misplacement::Listed)) && !known_rule(&item.rule)
}

fn parse(body: &str, line: u32, header: bool, leading: bool) -> Option<Vec<HostDirective>> {
    let (suffix, rest) = body
        .trim_start()
        .strip_prefix("no-mistakes-disable-")?
        .split_once(' ')?;
    let (directive, misplaced) = match suffix {
        "file" => (
            DisableDirective::File { line },
            (!header).then_some(Misplacement::AfterCode),
        ),
        "next-line" => (
            DisableDirective::NextLine { line },
            (!leading).then_some(Misplacement::NextLineAfterCode),
        ),
        "line" => (DisableDirective::Line { line }, None),
        _ => return None,
    };
    Some(HostDirective::read(rest.trim(), directive, misplaced))
}
