//! Directive syntax is interpreted only within Oxc's actual comment records.
use super::options::TS_LINT_DIRECTIVES;
use oxc_ast::ast::Program;
mod syntax;

#[derive(Clone, Debug)]
pub(crate) struct Suppression {
    pub directive: String,
    pub rules: Vec<String>,
    pub oxlint_rules: Vec<String>,
    pub line: usize,
}

pub(crate) fn collect_opaque(
    program: &Program<'_>,
    source: &str,
) -> Box<dyn std::any::Any + Send + Sync> {
    Box::new(collect(program, source))
}

pub(crate) fn collect(program: &Program<'_>, source: &str) -> Vec<Suppression> {
    let lines = line_starts(source);
    let first_code = program
        .directives
        .first()
        .map(|d| d.span.start)
        .or_else(|| {
            program
                .body
                .first()
                .map(|s| oxc_span::GetSpan::span(s).start)
        })
        .unwrap_or(u32::MAX);
    program
        .comments
        .iter()
        .filter_map(|comment| {
            let span = comment.content_span();
            let raw = source.get(span.start as usize..span.end as usize)?;
            let text = raw.trim_start_matches(syntax::directive_whitespace);
            // Keep one configured directive for all Biome scopes.
            if let Some(header) = [
                "biome-ignore",
                "biome-ignore-all",
                "biome-ignore-start",
                "biome-ignore-end",
            ]
            .into_iter()
            .find(|name| syntax::header(text, name))
            {
                let (categories, _) = text[header.len()..].split_once(':')?;
                let rules: Vec<_> = categories
                    .split_whitespace()
                    .filter(|id| *id == "lint" || id.starts_with("lint/"))
                    .map(str::to_owned)
                    .collect();
                if rules.is_empty() {
                    return None;
                }
                return Some(Suppression {
                    directive: "biome-ignore".into(),
                    rules,
                    oxlint_rules: Vec::new(),
                    line: lines.partition_point(|start| {
                        *start <= span.start as usize + raw.len() - text.len()
                    }),
                });
            }
            // Leading prose and JSDoc stars are not lint directive headers.
            let inline = ["eslint", "oxlint"]
                .iter()
                .any(|name| syntax::header(text, name));
            let suspicious = ["eslint-disable", "oxlint-disable"]
                .iter()
                .any(|name| text.starts_with(name));
            if inline
                || (suspicious
                    && !TS_LINT_DIRECTIVES
                        .iter()
                        .any(|name| syntax::header(text, name)))
            {
                let at = span.start as usize + raw.len() - text.len();
                return Some(Suppression {
                    directive: if text.starts_with("oxlint") {
                        "oxlint-proof-unknown"
                    } else {
                        "eslint-proof-unknown"
                    }
                    .into(),
                    rules: Vec::new(),
                    oxlint_rules: Vec::new(),
                    line: lines.partition_point(|start| *start <= at),
                });
            }
            let lint = TS_LINT_DIRECTIVES
                .iter()
                .copied()
                .find(|name| syntax::header(text, name));
            let (directive, text) = if let Some(directive) = lint {
                (directive, text)
            } else {
                if !comment.is_block() && !matches!(comment.kind, oxc_ast::ast::CommentKind::Line) {
                    return None;
                }
                let text = syntax::typescript_text(raw, comment.is_block());
                let directive = if !comment.is_block()
                    && span.start < first_code
                    && text
                        .get(.."@ts-nocheck".len())
                        .is_some_and(|s| s.eq_ignore_ascii_case("@ts-nocheck"))
                    && text["@ts-nocheck".len()..]
                        .chars()
                        .next()
                        .is_none_or(|c| c.is_whitespace() || c == ':')
                {
                    return Some(Suppression {
                        directive: "@ts-nocheck".into(),
                        rules: vec![],
                        oxlint_rules: vec![],
                        line: lines.partition_point(|start| *start <= span.start as usize),
                    });
                } else {
                    ["@ts-ignore", "@ts-expect-error"]
                        .into_iter()
                        .find(|name| text.starts_with(name))?
                };
                (directive, text)
            };
            let at = span.start as usize + raw.len() - text.len();
            let tail = text.strip_prefix(directive)?;
            let mut rules: Vec<_> = if directive.starts_with('@') {
                Vec::new()
            } else {
                syntax::without_reason(tail)
                    .split(',')
                    .map(syntax::rule_id)
                    .filter(|v| !v.is_empty())
                    .map(str::to_owned)
                    .collect()
            };
            rules.sort();
            rules.dedup();
            Some(Suppression {
                directive: directive.into(),
                rules,
                oxlint_rules: lint.map_or_else(Vec::new, |_| syntax::oxlint_rules(tail)),
                line: lines.partition_point(|start| *start <= at),
            })
        })
        .collect()
}

fn line_starts(source: &str) -> Vec<usize> {
    let mut lines = vec![0];
    for (at, c) in source.char_indices() {
        match c {
            '\r' => lines.push(
                at + if source.as_bytes().get(at + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                },
            ),
            '\n' if at == 0 || source.as_bytes()[at - 1] != b'\r' => lines.push(at + 1),
            '\u{2028}' | '\u{2029}' => lines.push(at + c.len_utf8()),
            _ => {}
        }
    }
    lines
}
