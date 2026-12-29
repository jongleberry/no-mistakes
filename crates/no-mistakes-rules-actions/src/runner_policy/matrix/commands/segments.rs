use super::{interpolated_expression_end, parse_matrix_path};

pub(super) enum Segment<'a> {
    Literal(&'a str),
    MatrixPath(&'a str, Vec<&'a str>),
    Argument(&'a str, Vec<&'a str>),
    Break,
}

/// Mask expressions with single words of equal byte length so the shell parser
/// can distinguish executable names from arguments without interpreting Actions.
pub(super) fn segments(script: &str) -> Option<Vec<Segment<'_>>> {
    let (tree, expressions) = parsed_paths(script, parse_matrix_path)?;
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
            edits.insert(
                (range.start, true),
                (range.end, Segment::MatrixPath(&script[range.clone()], path)),
            );
            // Both scanners locate hits by line. Separate adjacent commands so
            // a literal beside a matrix command keeps its own attribution.
            if let Some(command) = node.parent().and_then(|name| name.parent()) {
                command_end = command.end_byte();
                // Redirects wrap the command but do not own its arguments.
                let mut command = command;
                while let Some(parent) = command
                    .parent()
                    .filter(|p| p.kind() == "redirected_statement")
                {
                    command = parent;
                }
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

/// Shell operands can reference a matrix key even when the job cannot be expanded.
pub(crate) fn has_matrix_command(script: &str) -> bool {
    parsed_paths(script, |expr| {
        parse_matrix_path(expr).or_else(|| {
            let (context, key) = expr.split_once('[')?;
            let key = key
                .strip_suffix(']')?
                .trim()
                .strip_prefix('\'')?
                .strip_suffix('\'')?;
            (context.trim_end().eq_ignore_ascii_case("matrix") && !key.contains('\''))
                .then(|| vec![key])
        })
    })
    .is_some_and(|(tree, paths)| {
        paths.into_iter().any(|(range, _)| {
            let node = tree
                .root_node()
                .descendant_for_byte_range(range.start, range.end);
            // Stop at the nearest command so an argument inside a substitution
            // cannot inherit the enclosing command name.
            std::iter::successors(node, |n| n.parent())
                .take_while(|n| n.kind() != "command")
                .any(|n| n.kind() == "command_name")
        })
    })
}

type MatrixPath<'a> = (std::ops::Range<usize>, Vec<&'a str>);

fn parsed_paths<'a>(
    script: &'a str,
    path_for: impl Fn(&'a str) -> Option<Vec<&'a str>>,
) -> Option<(tree_sitter::Tree, Vec<MatrixPath<'a>>)> {
    let mut expressions = Vec::new();
    let mut masked = script.as_bytes().to_vec();
    let mut offset = 0;
    while let Some(start) = script[offset..].find("${{") {
        let start = offset + start;
        let inner = &script[start + 3..];
        let end = interpolated_expression_end(inner)?;
        offset = start + 3 + end + 2;
        masked[start..offset].fill(b'x');
        if let Some(path) = path_for(inner[..end].trim()) {
            expressions.push((start..offset, path));
        }
    }
    if expressions.is_empty() {
        return None;
    }
    Some((parse(&masked)?, expressions))
}

fn parse(script: &[u8]) -> Option<tree_sitter::Tree> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .ok()?;
    parser.parse(script, None)
}

/// An expansion can turn a separator into part of a comment or quoted word.
/// Only split at operators that still exist in the rendered shell syntax.
pub(super) fn separate(
    script: &mut String,
    mut breaks: Vec<(usize, usize, usize)>,
    labels: &mut [(std::ops::RangeInclusive<usize>, String)],
    inserted: &mut Vec<usize>,
    consumed: &mut [(usize, usize)],
) {
    if breaks.is_empty() {
        return;
    }
    let Some(tree) = parse(script.as_bytes()) else {
        return;
    };
    let mut pending = std::collections::BTreeSet::new();
    breaks.retain(|&(at, line, _)| {
        tree.root_node()
            .descendant_for_byte_range(at - 1, at)
            .is_some_and(|node| {
                if std::iter::successors(Some(node), |n| n.parent())
                    .any(|ancestor| ancestor.kind() == "heredoc_redirect")
                {
                    pending.insert(line + 1);
                    return false;
                }
                node.end_byte() == at && matches!(node.kind(), ";" | "&&" | "||" | "|" | "&")
            })
    });
    // A line with a pending heredoc must remain intact. Its hits cannot
    // safely be attributed to one executable by line alone.
    breaks.retain(|&(_, line, _)| !pending.contains(&(line + 1)));
    for (index, (range, label)) in labels.iter_mut().enumerate() {
        if pending.contains(range.start()) {
            label.clear();
        }
        let offset = breaks.partition_point(|&(_, _, count)| count <= index);
        *range = range.start() + offset..=range.end() + offset;
    }
    for (line, end) in consumed {
        *line += breaks.partition_point(|(at, _, _)| *at <= *end);
    }
    for line in inserted.iter_mut() {
        *line += breaks.partition_point(|&(_, before, _)| before < *line);
    }
    let mut output = String::with_capacity(script.len() + breaks.len());
    let mut from = 0;
    for (index, (at, line, _)) in breaks.into_iter().enumerate() {
        output.push_str(&script[from..at]);
        output.push('\n');
        inserted.push(line + index + 1);
        from = at;
    }
    inserted.sort_unstable();
    output.push_str(&script[from..]);
    *script = output;
}
