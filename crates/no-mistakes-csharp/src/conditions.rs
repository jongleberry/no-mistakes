use std::ops::Range;

#[derive(Clone, Debug)]
pub(super) struct Region {
    pub(super) range: Range<usize>,
    pub(super) conditions: Vec<(String, bool)>,
    pub(super) group: usize,
}

#[derive(Clone)]
pub(super) struct Frame {
    pub(super) group: usize,
    pub(super) inherited: Vec<(String, bool)>,
    pub(super) prior: Vec<(String, bool)>,
    pub(super) current: Option<Region>,
}

pub(super) fn close_current(frame: &mut Frame, end: usize, regions: &mut Vec<Region>) {
    if let Some(mut region) = frame.current.take() {
        region.range.end = end;
        if region.range.start < region.range.end {
            regions.push(region);
        }
    }
}

pub(super) fn lines(source: &str) -> impl Iterator<Item = (usize, &str)> {
    source.split_inclusive('\n').scan(0, |offset, line| {
        let start = *offset;
        *offset += line.len();
        Some((start, line))
    })
}

pub(super) fn directive(
    line: &str,
    line_start: usize,
    literal_ranges: &[Range<usize>],
) -> Option<(&'static str, String)> {
    let trimmed = line.trim_end_matches(['\r', '\n']);
    let rest = trimmed.trim_start();
    let hash_offset = line_start + (trimmed.len() - rest.len());
    if !rest.starts_with('#') || super::literals::in_ranges(hash_offset, literal_ranges) {
        return None;
    }
    let rest = rest[1..].trim_start();
    for name in ["endif", "elif", "else", "define", "undef", "if"] {
        let Some(tail) = rest.strip_prefix(name) else {
            continue;
        };
        if !tail.is_empty() && !tail.starts_with(char::is_whitespace) {
            continue;
        }
        let expression = strip_line_comment(tail).trim().to_owned();
        return Some((name, expression));
    }
    None
}

fn strip_line_comment(expression: &str) -> &str {
    expression.split("//").next().unwrap_or(expression)
}

pub(super) fn simple_condition(expression: &str, positive: bool) -> (String, bool) {
    let mut positive = positive;
    let mut expression = expression.trim();
    loop {
        if let Some(rest) = expression.strip_prefix('!') {
            positive = !positive;
            expression = rest.trim();
            continue;
        }
        if expression.starts_with('(') && expression.ends_with(')') && balanced(expression) {
            expression = expression[1..expression.len() - 1].trim();
            continue;
        }
        break;
    }
    let simple = expression
        .chars()
        .all(|ch| ch == '_' || ch.is_ascii_alphanumeric())
        && !expression.is_empty();
    (
        if simple {
            expression.to_owned()
        } else {
            String::new()
        },
        positive,
    )
}

fn balanced(expression: &str) -> bool {
    let mut depth = 0usize;
    for (index, ch) in expression.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 && index + 1 != expression.len() {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}
