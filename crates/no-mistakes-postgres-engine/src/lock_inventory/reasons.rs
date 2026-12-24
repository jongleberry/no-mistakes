pub mod fields;
#[derive(Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reason {
    pub category: Option<String>,
    pub other: Option<String>,
}
impl Reason {
    fn parse(body: &str) -> Self {
        let lower = body.to_ascii_lowercase();
        let category = fields::category(body, &lower).map(str::to_ascii_lowercase);
        match category.as_deref() {
            Some("order") => Self {
                category,
                other: fields::other(body, &lower).map(str::to_owned),
            },
            Some("ux") => Self {
                category,
                other: None,
            },
            _ => Self::default(),
        }
    }
}
use sqlparser::tokenizer::{Token, Whitespace};

/// Returns 1-based `(line, column)` positions of SQL comments matching `marker`.
pub fn sql_markers(source: &str, marker: &str) -> Vec<(usize, usize, Reason)> {
    no_mistakes_postgres_sql::parse::source_comments::source_tokens_with_location(source)
        .into_iter()
        .flat_map(|token| {
            let (body, delimiter_columns) = match token.token {
                Token::Whitespace(Whitespace::SingleLineComment { comment, prefix }) => {
                    (comment, prefix.chars().count())
                }
                Token::Whitespace(Whitespace::MultiLineComment(comment)) => (comment, 2),
                _ => return Vec::new(),
            };
            let start = token.span.start;
            marker_positions(
                &body,
                marker,
                start.line.max(1) as usize,
                start.column.max(1) as usize + delimiter_columns,
            )
            .collect()
        })
        .collect()
}

/// The OXC comment spans matching `marker`, keyed as `FileInventory::reason_lines`
/// is: a 1-based physical line, on no row of inserted text.
pub fn ts_lines(
    source: &str,
    spans: &[(u32, u32)],
    marker: &str,
) -> Vec<((usize, usize), Reason)> {
    let mut starts = vec![0];
    starts.extend(source.match_indices('\n').map(|(index, _)| index + 1));
    spans
        .iter()
        .filter_map(|&(start, end)| {
            let raw = source.get(start as usize..end as usize)?;
            let body = if let Some(rest) = raw.strip_prefix("//") {
                rest
            } else {
                let inner = raw.strip_prefix("/*")?;
                inner.strip_suffix("*/").unwrap_or(inner)
            };
            let line = starts.partition_point(|offset| *offset <= start as usize);
            Some(
                marker_positions(body, marker, line, 1)
                    .map(|(line, _, reason)| ((line, 0), reason)),
            )
        })
        .flatten()
        .collect()
}

/// The last reason within `window` lines above a site. Lines of inserted text
/// share a source line, so there the window counts rows of that text.
pub(super) fn nearest(
    reasons: &std::collections::BTreeMap<(usize, usize), Reason>,
    window: usize,
    line: usize,
    row: usize,
) -> Option<&Reason> {
    reasons
        .range((line.saturating_sub(window), 0)..=(line, row))
        .rev()
        .find(|((at, from), _)| *at < line || *from == 0 || row - from <= window)
        .map(|(_, reason)| reason)
}

fn marker_positions<'a>(
    body: &'a str,
    marker: &'a str,
    first_line: usize,
    first_column: usize,
) -> impl Iterator<Item = (usize, usize, Reason)> + 'a {
    body.lines().enumerate().filter_map(move |(index, line)| {
        let trimmed = line.trim_start();
        let content = if trimmed.starts_with(marker) {
            trimmed
        } else {
            trimmed.trim_start_matches('*').trim_start()
        };
        content.starts_with(marker).then(|| {
            let line_column = if index == 0 { first_column } else { 1 };
            let preceding = &line[..line.len() - content.len()];
            (
                first_line + index,
                line_column + preceding.chars().count(),
                Reason::parse(&content[marker.len()..]),
            )
        })
    })
}

/// Validates and normalizes `requireReasonComment` and `reasonCommentWindow` options.
pub fn compile(
    marker: Option<String>,
    window: Option<usize>,
) -> anyhow::Result<Option<(String, usize)>> {
    anyhow::ensure!(
        marker.is_some() || window.is_none(),
        "postgres-lock-inventory reasonCommentWindow requires requireReasonComment"
    );
    marker
        .map(|marker| {
            anyhow::ensure!(
                !marker.trim().is_empty() && !marker.contains(['\r', '\n']),
                "postgres-lock-inventory requireReasonComment must be a nonempty single-line marker"
            );
            Ok((marker.trim_start().to_owned(), window.unwrap_or(1)))
        })
        .transpose()
}

pub(super) fn match_routine_reason(
    bodies: &mut std::collections::HashMap<*const u8, std::collections::BTreeMap<usize, Reason>>,
    body: &str,
    decoded_line: usize,
    marker: &str,
    window: usize,
) -> Option<Reason> {
    let markers = bodies.entry(body.as_ptr()).or_insert_with(|| {
        sql_markers(body, marker)
            .into_iter()
            .map(|(line, _, reason)| (line, reason))
            .collect()
    });
    markers
        .range(decoded_line.saturating_sub(window)..=decoded_line)
        .next_back()
        .map(|(_, reason)| reason.clone())
}

#[cfg(test)]
mod tests;
