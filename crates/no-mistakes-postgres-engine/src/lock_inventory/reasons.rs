use sqlparser::{
    dialect::PostgreSqlDialect,
    tokenizer::{Token, Tokenizer, Whitespace},
};

pub fn sql_lines(source: &str, marker: &str) -> Vec<usize> {
    Tokenizer::new(&PostgreSqlDialect {}, source)
        .tokenize_with_location()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|token| {
            let (body, line) = match token.token {
                Token::Whitespace(Whitespace::SingleLineComment { comment, .. }) => {
                    (comment, token.span.start.line)
                }
                Token::Whitespace(Whitespace::MultiLineComment(comment)) => {
                    (comment, token.span.end.line)
                }
                _ => return None,
            };
            has_marker(&body, marker).then_some(line.max(1) as usize)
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
            has_marker(body, marker)
                .then(|| starts.partition_point(|offset| *offset <= end as usize))
        })
        .collect()
}

fn has_marker(body: &str, marker: &str) -> bool {
    body.lines().any(|line| {
        line.trim_start()
            .trim_start_matches('*')
            .trim_start()
            .starts_with(marker)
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
