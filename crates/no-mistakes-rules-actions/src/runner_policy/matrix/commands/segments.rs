use super::{interpolated_expression_end, parse_matrix_path};

pub(super) enum Segment<'a> {
    Literal(&'a str),
    MatrixPath(Vec<&'a str>),
    Argument(&'a str, Vec<&'a str>),
    Break,
}

/// Mask expressions with single words of equal byte length so the shell parser
/// can distinguish executable names from arguments without interpreting Actions.
pub(super) fn segments(script: &str) -> Option<Vec<Segment<'_>>> {
    let mut expressions = Vec::new();
    let mut masked = script.as_bytes().to_vec();
    let mut offset = 0;
    while let Some(start) = script[offset..].find("${{") {
        let start = offset + start;
        let inner = &script[start + 3..];
        let end = interpolated_expression_end(inner)?;
        offset = start + 3 + end + 2;
        masked[start..offset].fill(b'x');
        if let Some(path) = parse_matrix_path(inner[..end].trim()) {
            expressions.push((start..offset, path));
        }
    }
    if expressions.is_empty() {
        return None;
    }
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(&masked, None)?;
    let mut edits = std::collections::BTreeMap::new();

    let mut command_end = 0;
    for (range, path) in expressions {
        let node = tree
            .root_node()
            .descendant_for_byte_range(range.start, range.end)?;
        if node
            .parent()
            .is_some_and(|parent| parent.kind() == "command_name" && parent.byte_range() == range)
        {
            edits.insert((range.start, true), (range.end, Segment::MatrixPath(path)));
            // Both scanners locate hits by line. Separate adjacent commands so
            // a literal beside a matrix command keeps its own attribution.
            if let Some(command) = node.parent().and_then(|name| name.parent()) {
                command_end = command.end_byte();
                for separator in [command.prev_sibling(), command.next_sibling()]
                    .into_iter()
                    .flatten()
                {
                    if matches!(separator.kind(), ";" | "&&" | "||" | "|" | "&") {
                        let at = separator.end_byte();
                        edits.entry((at, false)).or_insert((at, Segment::Break));
                    }
                }
            }
        } else if range.end <= command_end {
            edits.insert(
                (range.start, true),
                (range.end, Segment::Argument(&script[range], path)),
            );
        }
    }
    let mut parts = Vec::new();
    let mut from = 0;
    for ((start, _), (end, part)) in edits {
        parts.push(Segment::Literal(&script[from..start]));
        parts.push(part);
        from = end;
    }
    parts.push(Segment::Literal(&script[from..]));
    Some(parts)
}
