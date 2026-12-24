use std::ops::Range;

/// The quoted parts of a line, each with the range it covers with its quotes.
pub(super) fn fragments(line: &str) -> Vec<(Range<usize>, &str)> {
    let mut fragments = Vec::new();
    let mut at = 0;
    while let Some((open, open_len, close)) = next_open(&line[at..]) {
        let start = at + open;
        let body = start + open_len;
        let Some(len) = line[body..].find(close) else {
            break;
        };
        at = body + len + close.len();
        fragments.push((start..at, &line[body..body + len]));
    }
    fragments
}

fn next_open(rest: &str) -> Option<(usize, usize, &'static str)> {
    let double = rest.find('"').map(|idx| (idx, 1, "\""));
    let single = rest.find("='").map(|idx| (idx, 2, "'"));
    match (double, single) {
        (Some(d), Some(s)) => Some(if d.0 <= s.0 { d } else { s }),
        (Some(d), None) => Some(d),
        (None, Some(s)) => Some(s),
        (None, None) => None,
    }
}
