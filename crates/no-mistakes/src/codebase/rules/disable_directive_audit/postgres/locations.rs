use super::super::{eslint_plugin_rules::is_eslint_plugin_rule, known_rules::known_rule};
use super::{
    disable_directives, has_disable_comment, project, relative_slash_path, AuditScope,
    DirectiveStatus, DisableDirective, Path, PreparedComment,
};
use crate::codebase::postgres::EmbeddedSqlSourcePosition;

#[doc(hidden)]
pub struct SqlText<'a> {
    #[doc(hidden)]
    pub sql: &'a str,
    #[doc(hidden)]
    pub positions: &'a [EmbeddedSqlSourcePosition],
    #[doc(hidden)]
    pub base: u32,
}

struct Candidate {
    line: u32,
    column: usize,
    rule: String,
    trailing: Option<String>,
}

#[doc(hidden)]
pub fn collect(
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
            (named.rule == rule).then_some(Candidate {
                line,
                column: raw.len() - raw.trim_start().len() + 1,
                rule: named.rule,
                trailing: None,
            })
        });
    for Candidate {
        line: sql_line,
        column,
        rule: name,
        trailing,
    } in leading.chain(sql_comments(sql, rule))
    {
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
            _ if has_disable_comment(&source, line.saturating_add(1), &name) => {
                DisableDirective::NextLine { line }
            }
            _ => continue,
        };
        let status = if name == rule {
            DirectiveStatus::Enabled
        } else {
            DirectiveStatus::Unknown
        };
        comments.push(PreparedComment {
            file: relative_slash_path(root, path),
            rule: name,
            directive: project(directive),
            status,
            consumers: Vec::new(),
        });
    }
}

// Only actual PostgreSQL comments can explain a failed attempt. A quoted
// marker or a comment on a different fragment must not change the message.
fn sql_comments(sql: &str, rule: &str) -> Vec<Candidate> {
    use no_mistakes_ts_facts::comment_parser::rule_part_matches;
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::tokenizer::{Token, Tokenizer, Whitespace};
    if !sql.contains("--") {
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
            if prefix != "--" || !comment.trim_start().starts_with("no-mistakes-disable-") {
                return None;
            }
            let line = token.span.start.line as u32;
            let column = token.span.start.column as usize;
            let raw = sql.lines().nth(line as usize - 1)?;
            if raw.trim_start().starts_with("--") {
                // A typo has no matching application. Recognize it only in an
                // actual SQL comment, never in a quoted value in a query.
                let part = comment
                    .trim()
                    .strip_prefix("no-mistakes-disable-next-line ")?;
                let name = no_mistakes_rule_kernel::disable_comments::named_rule(part.trim());
                if name.is_empty() || known_rule(name) || is_eslint_plugin_rule(name) {
                    return None;
                }
                return Some(Candidate {
                    line,
                    column,
                    rule: name.to_owned(),
                    trailing: None,
                });
            }
            let part = comment.trim().strip_prefix("no-mistakes-disable-line ")?;
            rule_part_matches(part.trim(), rule).then(|| Candidate {
                line,
                column,
                rule: rule.to_owned(),
                trailing: Some(format!("--{}", comment.trim_end())),
            })
        })
        .collect()
}
