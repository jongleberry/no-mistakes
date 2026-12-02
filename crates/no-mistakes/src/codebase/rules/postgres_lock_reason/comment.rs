pub(super) const DEFAULT_MARKER: &str = "lock-reason";
const PREVENTS: &str = "prevents:";
const CATEGORY: &str = "category:";
const WRITER: &str = "writer:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ReasonStatus {
    Absent,
    MissingBoth,
    MissingPrevents,
    MissingWriter,
    Valid,
    Ux,
}

impl ReasonStatus {
    pub(super) fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Ux, _) | (_, Self::Ux) => Self::Ux,
            (Self::Valid, _) | (_, Self::Valid) => Self::Valid,
            (Self::MissingPrevents, _) | (_, Self::MissingPrevents) => Self::MissingPrevents,
            (Self::MissingWriter, _) | (_, Self::MissingWriter) => Self::MissingWriter,
            (Self::MissingBoth, _) | (_, Self::MissingBoth) => Self::MissingBoth,
            (Self::Absent, Self::Absent) => Self::Absent,
        }
    }
}

pub(super) fn parse_reason_text(tag: &str, body: &str) -> ReasonStatus {
    let cleaned = strip_block_stars(body, tag);
    let lower = cleaned.to_ascii_lowercase();
    let mut best = ReasonStatus::Absent;
    let mut offset = 0;
    while let Some(rel) = find_label(&lower[offset..], tag) {
        let start = offset + rel + tag.len();
        let end = next_marker(&lower[start..], tag).map_or(cleaned.len(), |next| start + next);
        best = best.merge(parse_after_tag(&cleaned[start..end], &lower[start..end]));
        if best == ReasonStatus::Ux {
            return best;
        }
        offset = end;
    }
    best
}

fn parse_after_tag(text: &str, lower: &str) -> ReasonStatus {
    let prevents = find_label(lower, PREVENTS);
    let writer = find_label(lower, WRITER);
    let has_prevents = prevents.is_some_and(|start| {
        let val_start = start + PREVENTS.len();
        let val_end = next_label_boundary(lower, val_start);
        has_content(&text[val_start..val_end])
    });
    let has_writer = writer.is_some_and(|start| {
        let val_start = start + WRITER.len();
        let val_end = next_label_boundary(lower, val_start);
        has_content(&text[val_start..val_end])
    });
    match (has_prevents, has_writer) {
        (true, true) if is_ux(text, lower) => ReasonStatus::Ux,
        (true, true) => ReasonStatus::Valid,
        (false, true) => ReasonStatus::MissingPrevents,
        (true, false) => ReasonStatus::MissingWriter,
        (false, false) => ReasonStatus::MissingBoth,
    }
}

fn next_label_boundary(lower: &str, after: usize) -> usize {
    [PREVENTS, WRITER, CATEGORY]
        .into_iter()
        .filter_map(|label| find_label(&lower[after..], label))
        .min()
        .map_or(lower.len(), |offset| after + offset)
}

fn is_ux(text: &str, lower: &str) -> bool {
    find_label(lower, CATEGORY).is_some_and(|offset| {
        let start = offset + CATEGORY.len();
        text[start..next_label_boundary(lower, start)]
            .trim_start()
            .split([';', ',', '\n'])
            .next()
            .is_some_and(|category| category.trim_end().eq_ignore_ascii_case("ux"))
    })
}

fn has_content(slice: &str) -> bool {
    let trimmed = slice
        .trim_matches(|ch: char| ch.is_whitespace() || matches!(ch, ';' | ',' | '-' | ':' | '|'));
    trimmed.chars().any(char::is_alphanumeric)
}

fn next_marker(body: &str, tag: &str) -> Option<usize> {
    let first = find_label(body, tag)?;
    if matches!(tag, PREVENTS | WRITER | CATEGORY) && !body[..first].ends_with('\n') {
        let start = first + tag.len();
        find_label(&body[start..], tag).map(|next| start + next)
    } else {
        Some(first)
    }
}

fn find_label(lower: &str, label: &str) -> Option<usize> {
    let bytes = lower.as_bytes();
    let first_char_bytes = label.chars().next()?.len_utf8();
    let mut start = 0;
    while let Some(relative) = lower[start..].find(label) {
        let pos = start + relative;
        let boundary =
            pos == 0 || !matches!(bytes[pos - 1], b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-');
        if boundary {
            return Some(pos);
        }
        start = pos + first_char_bytes;
    }
    None
}

fn strip_block_stars(body: &str, tag: &str) -> String {
    let mut out = String::with_capacity(body.len());
    for (index, line) in body.lines().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let mut line = line.trim_start();
        while let Some(rest) = line.strip_prefix('*') {
            if line
                .get(..tag.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(tag))
            {
                break;
            }
            line = rest.trim_start();
        }
        out.push_str(line);
    }
    out
}

pub(super) fn reason_message(
    file: &str,
    line: usize,
    category: &str,
    status: ReasonStatus,
    marker: &str,
) -> String {
    match status {
        ReasonStatus::MissingPrevents => format!(
            "{file}:{line}: PostgreSQL {category} lock has a `{marker}:` comment missing `prevents:`. Name the outcome the lock prevents alongside `writer:`, for example: `{marker}: prevents: <outcome>; writer: <competing writer>`"
        ),
        ReasonStatus::MissingWriter => format!(
            "{file}:{line}: PostgreSQL {category} lock has a `{marker}:` comment missing `writer:`. Name the competing writer alongside `prevents:`, for example: `{marker}: prevents: <outcome>; writer: <competing writer>`"
        ),
        ReasonStatus::MissingBoth => format!(
            "{file}:{line}: PostgreSQL {category} lock has a `{marker}:` comment missing both `prevents:` and `writer:`. Name the outcome the lock prevents and the competing writer, for example: `{marker}: prevents: <outcome>; writer: <competing writer>`"
        ),
        ReasonStatus::Absent | ReasonStatus::Valid | ReasonStatus::Ux => format!(
            "{file}:{line}: PostgreSQL {category} lock has no `{marker}:` comment. Add one in the same statement or on the line directly above naming what the lock prevents and the competing writer, for example: `{marker}: prevents: <outcome>; writer: <competing writer>`"
        ),
    }
}
