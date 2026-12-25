use super::{placeholders, tags};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;
use std::path::PathBuf;

mod binds;
mod compose;
pub(in crate::embedded) use binds::{for_rendered_expression, try_for_spliced_expression};
pub(in crate::embedded) mod origins;
mod variants;
pub(in crate::embedded) use variants::piece;
mod pinned;
pub(in crate::embedded) use pinned::{pin_unmapped, pinned, replace};
mod template;
use template::template_positions;
pub(in crate::embedded) use template::Expansions;
mod defaults;
mod escapes;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

/// A recovered SQL position whose physical source-line offset changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedSqlSourcePosition {
    pub sql_line: u32,
    pub sql_column: u32,
    pub source_line: u32,
    /// Present when SQL originated in a different module from its executor.
    pub source_path: Option<PathBuf>,
    /// The line is part of inserted text, so it shares `source_line` with the
    /// other lines of that text. Tells two places in that text apart.
    pub inserted: bool,
}

pub(super) fn for_expression(
    expr: &Expression<'_>,
    source: &str,
    start: usize,
    line: u32,
) -> Vec<EmbeddedSqlSourcePosition> {
    try_for_expression_with_offset(expr, source, start, line, 0, None).unwrap_or_default()
}

pub(super) fn try_for_expression_with_offset(
    expr: &Expression<'_>,
    source: &str,
    start: usize,
    line: u32,
    placeholder_offset: usize,
    spliced: Option<(&Expansions, &str)>,
) -> Option<Vec<EmbeddedSqlSourcePosition>> {
    let expr = unwrap_ts_wrappers(expr);
    let mut out = Positions {
        origin: line,
        placeholder_offset,
        ..Positions::default()
    };
    let line = line + newlines(&source[start..expr.span().start as usize]);
    match expr {
        Expression::StringLiteral(literal) => {
            let raw = &source[literal.span.start as usize + 1..literal.span.end as usize - 1];
            let decoded = no_mistakes_ts_facts::ast::js_literal(literal);
            out.append(raw, decoded.as_ref(), line, false);
        }
        Expression::TemplateLiteral(template) => {
            let holes = match spliced {
                Some((expansions, sql)) if !template.expressions.is_empty() => {
                    if let Some(holes) = template::used_by(template, expansions, sql) {
                        Some(holes)
                    } else if super::unpublished_sql_text(expr).as_deref() == Some(sql) {
                        None
                    } else {
                        return None;
                    }
                }
                _ => None,
            };
            template_positions(template, source, line, &mut out, false, holes);
        }
        Expression::TaggedTemplateExpression(tagged) => {
            if spliced.is_some_and(|(_, sql)| {
                super::unpublished_sql_text(expr).is_some_and(|raw| newlines(&raw) != newlines(sql))
            }) {
                return None;
            }
            let quasi = &tagged.quasi;
            let at =
                line + newlines(&source[tagged.span.start as usize..quasi.span.start as usize]);
            let raw = tags::is_string_raw_tag_spelling(&tagged.tag);
            template_positions(quasi, source, at, &mut out, raw, None);
        }
        _ => compose::try_append(expr, source, expr.span().start as usize, line, &mut out)
            .then_some(())?,
    }
    Some(out.positions)
}

fn newlines(text: &str) -> u32 {
    text.bytes().filter(|byte| *byte == b'\n').count() as u32
}

struct Positions {
    positions: Vec<EmbeddedSqlSourcePosition>,
    line: u32,
    column: u32,
    origin: u32,
    placeholder_offset: usize,
    /// Set while appending text that has no source lines of its own.
    inserted: bool,
}
impl Positions {
    fn record(&mut self, source_line: u32) {
        let expected = self
            .positions
            .last()
            .map(|position| position.source_line + self.line - position.sql_line)
            .unwrap_or(self.origin + self.line - 1);
        if expected != source_line {
            self.positions.push(EmbeddedSqlSourcePosition {
                sql_line: self.line,
                sql_column: self.column,
                source_line,
                source_path: None,
                inserted: self.inserted,
            });
        }
    }
    fn placeholder(&mut self, index: usize, line: u32) {
        let index = index + self.placeholder_offset;
        self.record(line);
        self.column += placeholders::PLACEHOLDER_MARKER.len() as u32 + index.ilog10() + 1;
    }
    fn append(&mut self, raw: &str, decoded: &str, mut source_line: u32, raw_mode: bool) {
        if !raw.contains('\n') || raw == decoded {
            self.append_bulk(decoded, source_line, raw == decoded);
            return;
        }
        let mut at = 0;
        let mut extra = 0;
        let mut characters = decoded.chars();
        while let Some(character) = characters.next() {
            if extra == 0 && !raw_mode {
                while let Some(width) = escapes::continuation(&raw[at..]) {
                    source_line += newlines(&raw[at..at + width]);
                    at += width;
                }
            }
            self.record(source_line);
            // Ordinary ASCII surrounding an escape has identical cooked width.
            let run = raw[at..]
                .bytes()
                .take_while(|byte| byte.is_ascii() && !matches!(byte, b'\\' | b'\n' | b'\r'))
                .count();
            if extra == 0 && run > 1 {
                characters.nth(run - 2);
                at += run;
                self.column += run as u32;
                continue;
            }
            if extra > 0 {
                extra -= 1;
            } else {
                let width = escapes::width(&raw[at..], raw_mode);
                extra = escapes::extra_characters(&raw[at..], width, raw_mode);
                source_line += newlines(&raw[at..at + width]);
                at += width;
            }
            if character == '\n' {
                self.line += 1;
                self.column = 1;
            } else {
                self.column += 1;
            }
        }
    }

    fn append_bulk(&mut self, decoded: &str, mut source_line: u32, physical: bool) {
        self.record(source_line);
        for segment in decoded.split_inclusive('\n') {
            if segment.ends_with('\n') {
                self.line += 1;
                self.column = 1;
                if physical {
                    source_line += 1;
                }
                self.record(source_line);
            } else {
                self.column += segment.chars().count() as u32;
            }
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod binds_tests;
