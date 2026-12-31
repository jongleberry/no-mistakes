#[derive(Clone, Copy)]
enum InlinePart<'a> {
    Lit(&'a str),
    Param { optional: bool, rest: bool },
}

pub fn has_inline_param(segment: &str) -> bool {
    if segment.starts_with(':') || segment == "*" || segment == "**" {
        return false;
    }
    let mut rest = segment;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(']') else {
            return false;
        };
        let (content, next) = if after.as_bytes().get(close + 1) == Some(&b']') {
            (&after[..close + 1], &after[close + 2..])
        } else {
            (&after[..close], &after[close + 1..])
        };
        if parse_inline_param(content).is_some() {
            return true;
        }
        rest = next;
    }
    false
}

pub(in crate::matcher) fn literal_eq(reference: &str, pattern: &str) -> bool {
    if reference == pattern {
        return true;
    }
    if !pattern.contains('%') && !reference.contains('%') {
        return false;
    }
    let (a, b) = (reference.as_bytes(), pattern.as_bytes());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b'%' && b[j] == b'%' && i + 2 < a.len() && j + 2 < b.len() {
            if !a[i + 1].eq_ignore_ascii_case(&b[j + 1])
                || !a[i + 2].eq_ignore_ascii_case(&b[j + 2])
            {
                return false;
            }
            i += 3;
            j += 3;
            continue;
        }
        if a[i] != b[j] {
            return false;
        }
        i += 1;
        j += 1;
    }
    i == a.len() && j == b.len()
}

pub(in crate::matcher) fn inline_segment_matches(reference: &str, pattern: &str) -> bool {
    let parts = tokenize_inline(pattern);
    let mut dead = vec![false; (reference.len() + 1) * (parts.len() + 1)];
    inline_dp(reference, &parts, 0, 0, &mut dead)
}

fn tokenize_inline(pattern: &str) -> Vec<InlinePart<'_>> {
    let mut parts = Vec::new();
    let mut rest = pattern;
    while let Some(open) = rest.find('[') {
        if open > 0 {
            parts.push(InlinePart::Lit(&rest[..open]));
        }
        let after = &rest[open + 1..];
        let Some(close) = after.find(']') else {
            parts.push(InlinePart::Lit(rest));
            return parts;
        };
        let (content, next) = if after.as_bytes().get(close + 1) == Some(&b']') {
            (&after[..close + 1], &after[close + 2..])
        } else {
            (&after[..close], &after[close + 1..])
        };
        if let Some((optional, rest_param)) = parse_inline_param(content) {
            parts.push(InlinePart::Param {
                optional,
                rest: rest_param,
            });
        } else {
            let consumed = rest.len() - next.len();
            parts.push(InlinePart::Lit(&rest[open..consumed]));
        }
        rest = next;
    }
    if !rest.is_empty() {
        parts.push(InlinePart::Lit(rest));
    }
    parts
}

fn parse_inline_param(content: &str) -> Option<(bool, bool)> {
    let (optional, inner) = match content.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        Some(inner) => (true, inner),
        None => (false, content),
    };
    let (is_rest, name) = match inner.strip_prefix("...") {
        Some(inner) => (true, inner),
        None => (false, inner),
    };
    (!name.is_empty()
        && !name.starts_with("x+")
        && !name.starts_with("u+")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
    .then_some((optional, is_rest))
}

fn inline_dp(
    reference: &str,
    parts: &[InlinePart<'_>],
    rp: usize,
    pi: usize,
    dead: &mut [bool],
) -> bool {
    if pi == parts.len() {
        return rp == reference.len();
    }
    let key = rp * (parts.len() + 1) + pi;
    if dead[key] {
        return false;
    }
    let matched = match parts[pi] {
        InlinePart::Lit(lit) => {
            let rem = &reference[rp..];
            if let Some(rest) = rem.strip_prefix(lit) {
                inline_dp(reference, parts, reference.len() - rest.len(), pi + 1, dead)
            } else if lit.contains('%') || rem.contains('%') {
                (1..=rem.len()).any(|len| {
                    rem.is_char_boundary(len)
                        && literal_eq(&rem[..len], lit)
                        && inline_dp(reference, parts, rp + len, pi + 1, dead)
                })
            } else {
                false
            }
        }
        InlinePart::Param { optional, rest } => {
            let min = usize::from(!optional && !rest);
            ((rp + min)..=reference.len()).any(|end| {
                reference.is_char_boundary(end) && inline_dp(reference, parts, end, pi + 1, dead)
            })
        }
    };
    if !matched {
        dead[key] = true;
    }
    matched
}
