pub const DEFAULT_MARKER: &str = "lock-reason";
use no_mistakes_postgres_engine::lock_inventory::reasons::fields::{
    category, find_label, has_content, next_label_boundary, other, CATEGORY, OTHER, PREVENTS,
    WRITER,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReasonStatus {
    Absent,
    MissingOther,
    MissingBoth,
    MissingPrevents,
    MissingWriter,
    Valid,
    Ux,
}

impl ReasonStatus {
    pub fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Ux, _) | (_, Self::Ux) => Self::Ux,
            (Self::Valid, _) | (_, Self::Valid) => Self::Valid,
            (Self::MissingOther, _) | (_, Self::MissingOther) => Self::MissingOther,
            (Self::MissingPrevents, _) | (_, Self::MissingPrevents) => Self::MissingPrevents,
            (Self::MissingWriter, _) | (_, Self::MissingWriter) => Self::MissingWriter,
            (Self::MissingBoth, _) | (_, Self::MissingBoth) => Self::MissingBoth,
            (Self::Absent, Self::Absent) => Self::Absent,
        }
    }
}

pub fn parse_reason_text(tag: &str, body: &str) -> ReasonStatus {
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
        (true, true) if category(text, lower).is_some_and(|c| c.eq_ignore_ascii_case("ux")) => {
            ReasonStatus::Ux
        }
        (true, true)
            if category(text, lower).is_some_and(|c| c.eq_ignore_ascii_case("order"))
                && other(text, lower).is_none() =>
        {
            ReasonStatus::MissingOther
        }
        (true, true) => ReasonStatus::Valid,
        (false, true) => ReasonStatus::MissingPrevents,
        (true, false) => ReasonStatus::MissingWriter,
        (false, false) => ReasonStatus::MissingBoth,
    }
}

fn next_marker(body: &str, tag: &str) -> Option<usize> {
    let first = find_label(body, tag)?;
    if matches!(tag, PREVENTS | WRITER | CATEGORY | OTHER) && !body[..first].ends_with('\n') {
        let start = first + tag.len();
        find_label(&body[start..], tag).map(|next| start + next)
    } else {
        Some(first)
    }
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

pub fn reason_message(
    file: &str,
    line: usize,
    category: &str,
    status: ReasonStatus,
    marker: &str,
) -> String {
    match status {
        ReasonStatus::MissingOther => format!("{file}:{line}: PostgreSQL {category} lock has a `{marker}:` order reason missing `other:`. Name the upstream lock so reviewers can tell when this lock can be removed, for example `other: fn_project`."),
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

#[cfg(test)]
mod tests;
