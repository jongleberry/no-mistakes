use sqlparser::{
    dialect::PostgreSqlDialect,
    tokenizer::{Token, Tokenizer, Whitespace},
};

pub fn sql_lines(source: &str, marker: &str) -> Vec<usize> {
    let mut tokens = Vec::new();
    let _ =
        Tokenizer::new(&PostgreSqlDialect {}, source).tokenize_with_location_into_buf(&mut tokens);
    tokens
        .into_iter()
        .flat_map(|token| {
            let (body, line) = match token.token {
                Token::Whitespace(Whitespace::SingleLineComment { comment, .. }) => {
                    (comment, token.span.start.line)
                }
                Token::Whitespace(Whitespace::MultiLineComment(comment)) => {
                    (comment, token.span.start.line)
                }
                _ => return Vec::new(),
            };
            marker_lines(&body, marker, line.max(1) as usize).collect()
        })
        .collect()
}

pub fn ts_lines(source: &str, spans: &[(u32, u32)], marker: &str) -> Vec<usize> {
    let mut starts = vec![0];
    starts.extend(source.match_indices('\n').map(|(index, _)| index + 1));
    spans
        .iter()
        .filter_map(|&(start, end)| {
            let body = source.get(start as usize..end as usize)?;
            let body = body
                .strip_prefix("//")
                .or_else(|| body.strip_prefix("/*"))?;
            let line = starts.partition_point(|offset| *offset <= start as usize);
            Some(marker_lines(body, marker, line))
        })
        .flatten()
        .collect()
}

fn marker_lines<'a>(
    body: &'a str,
    marker: &'a str,
    first_line: usize,
) -> impl Iterator<Item = usize> + 'a {
    body.lines().enumerate().filter_map(move |(index, line)| {
        line.trim_start()
            .trim_start_matches('*')
            .trim_start()
            .starts_with(marker)
            .then_some(first_line + index)
    })
}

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
            anyhow::ensure!(!marker.trim().is_empty() && !marker.contains(['\r', '\n']),
            "postgres-lock-inventory requireReasonComment must be a nonempty single-line marker");
            Ok((marker, window.unwrap_or(1)))
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    #[test]
    fn sql_reason_markers_before_lexer_errors_are_preserved() {
        let sql = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-lock-inventory/fixture/reason-lexer-error/locks.sql"
        ));
        assert_eq!(super::sql_lines(sql, "deadlock-safe:"), vec![1]);
    }
}
