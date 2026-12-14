use super::ActionUse;
use crate::yaml_document::Document;
use granit_parser::ScalarStyle;

pub(super) fn push_use<'doc>(
    doc: &'doc Document,
    source_lines: &[&str],
    key_id: usize,
    val_id: usize,
    in_flow_mapping: bool,
    alias_line: Option<usize>,
    out: &mut Vec<ActionUse<'doc>>,
) {
    let Some(value) = doc.scalar(val_id).map(str::trim).filter(|v| !v.is_empty()) else {
        return;
    };
    let (line, comment_line, continuation_quote) = resolve_lines(
        doc,
        source_lines,
        key_id,
        val_id,
        in_flow_mapping,
        alias_line,
    );
    out.push(ActionUse {
        key_id,
        value,
        line,
        comment_line,
        continuation_quote,
    });
}

fn resolve_lines(
    doc: &Document,
    source_lines: &[&str],
    key_id: usize,
    val_id: usize,
    in_flow_mapping: bool,
    alias_line: Option<usize>,
) -> (usize, usize, Option<char>) {
    let node = &doc.nodes[val_id];
    if doc.is_alias(val_id) {
        return (alias_line.unwrap_or(node.line), node.line, None);
    }
    if !matches!(
        node.scalar_style,
        Some(ScalarStyle::Literal | ScalarStyle::Folded)
    ) {
        let quote = match node.scalar_style {
            Some(ScalarStyle::DoubleQuoted) if node.end_line > node.line => Some('"'),
            Some(ScalarStyle::SingleQuoted) if node.end_line > node.line => Some('\''),
            _ => None,
        };
        let is_quoted = matches!(
            node.scalar_style,
            Some(ScalarStyle::SingleQuoted | ScalarStyle::DoubleQuoted)
        );
        let reported_line = if in_flow_mapping && is_quoted {
            doc.nodes[key_id].line
        } else {
            node.line
        };
        return (alias_line.unwrap_or(reported_line), node.end_line, quote);
    }
    let key_line = doc.nodes[key_id].line;
    let header_line = (key_line..node.line)
        .rev()
        .find(|&candidate| doc.comment(candidate).is_some())
        .or_else(|| super::super::fallback::block_header_line(source_lines, key_line, node.line))
        .unwrap_or(key_line);
    let last = node.end_line.min(source_lines.len());
    let content_line = (node.line..=last)
        .find(|&line_no| {
            let trimmed = source_lines[line_no - 1].trim();
            !trimmed.is_empty() && !trimmed.starts_with('#')
        })
        .unwrap_or(node.line);
    (alias_line.unwrap_or(content_line), header_line, None)
}
