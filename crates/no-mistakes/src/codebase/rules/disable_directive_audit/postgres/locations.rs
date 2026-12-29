use super::{
    disable_directives, has_disable_comment, project, relative_slash_path, AuditScope,
    DirectiveStatus, DisableDirective, Path, PreparedComment,
};
use crate::codebase::postgres::EmbeddedSqlSourcePosition;

pub(super) struct SqlText<'a> {
    pub(super) sql: &'a str,
    pub(super) positions: &'a [EmbeddedSqlSourcePosition],
    pub(super) base: u32,
}

pub(super) fn collect(
    comments: &mut Vec<PreparedComment>,
    scope: &AuditScope<'_>,
    path: &Path,
    text: SqlText<'_>,
) {
    let AuditScope {
        root,
        rule,
        selected,
        sources,
        selector_skipped,
    } = *scope;
    let sql = text.sql;
    if !sql.contains("no-mistakes-disable-") {
        return;
    }
    let leading = disable_directives(sql, true)
        .into_iter()
        .filter_map(|named| {
            let DisableDirective::NextLine { line } = named.directive else {
                return None;
            };
            let raw = sql.lines().nth(line as usize - 1)?;
            (named.rule == rule).then_some((line, raw.len() - raw.trim_start().len() + 1, None))
        });
    for (sql_line, column, trailing) in leading.chain(trailing_comments(sql, rule)) {
        let origin = text
            .positions
            .partition_point(|origin| {
                (origin.sql_line, origin.sql_column) <= (sql_line, column as u32)
            })
            .checked_sub(1)
            .map(|index| &text.positions[index]);
        let path = origin
            .and_then(|origin| origin.source_path.as_deref())
            .unwrap_or(path);
        if !selected.contains(path)
            || selector_skipped
                .get(path)
                .is_some_and(|rules| rules.contains(rule))
        {
            continue;
        }
        let line = origin.map_or(sql_line + text.base.saturating_sub(1), |origin| {
            origin.source_line + sql_line - origin.sql_line
        });
        let Some(source) =
            crate::codebase::rules::suppression::read_directive_source(sources, path)
        else {
            continue;
        };
        let directive = match trailing {
            Some(comment)
                if source
                    .lines()
                    .nth(line as usize - 1)
                    .is_some_and(|raw| raw.contains(&comment)) =>
            {
                DisableDirective::Line { line }
            }
            Some(_) => continue,
            _ if has_disable_comment(&source, line.saturating_add(1), rule) => {
                DisableDirective::NextLine { line }
            }
            _ => continue,
        };
        comments.push(PreparedComment {
            file: relative_slash_path(root, path),
            rule: rule.to_owned(),
            directive: project(directive),
            status: DirectiveStatus::Enabled,
            consumers: Vec::new(),
        });
    }
}

// Only actual PostgreSQL comments can explain a failed attempt. A quoted
// marker or a comment on a different fragment must not change the message.
fn trailing_comments(sql: &str, rule: &str) -> Vec<(u32, usize, Option<String>)> {
    use no_mistakes_ts_facts::comment_parser::rule_part_matches;
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::tokenizer::{Token, Tokenizer, Whitespace};
    if !sql.contains("no-mistakes-disable-line ") {
        return Vec::new();
    }
    let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize_with_location() else {
        return Vec::new();
    };
    tokens
        .into_iter()
        .filter_map(|token| {
            let Token::Whitespace(Whitespace::SingleLineComment { prefix, comment }) = token.token
            else {
                return None;
            };
            let part = comment.trim().strip_prefix("no-mistakes-disable-line ")?;
            let line = token.span.start.line as u32;
            let raw = sql.lines().nth(line as usize - 1)?;
            (prefix == "--"
                && rule_part_matches(part.trim(), rule)
                && !raw.trim_start().starts_with("--"))
            .then(|| {
                (
                    line,
                    token.span.start.column as usize,
                    Some(format!("--{}", comment.trim_end())),
                )
            })
        })
        .collect()
}
