use super::Span;
use crate::codebase::postgres::embedded::{
    is_string_raw_tag_spelling, member_query_receiver, query_text_alternatives,
};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    CallExpression, Expression, ObjectPropertyKind, Program, StringLiteral,
    TaggedTemplateExpression, TemplateElement, TemplateLiteral,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct LiteralValues<'a> {
    pub(super) text: BTreeMap<u32, &'a str>,
    pub(super) sql_parts: BTreeMap<u32, String>,
}

pub(super) fn collect<'a>(
    program: &Program<'a>,
    calls: &BTreeSet<Span>,
    extra_ranges: &BTreeSet<Span>,
) -> LiteralValues<'a> {
    let all: BTreeSet<Span> = calls
        .iter()
        .copied()
        .chain(extra_ranges.iter().copied())
        .collect();
    let mut end = 0;
    let mut ranges = Vec::new();
    for (start, stop) in all {
        if stop > end {
            end = stop;
            ranges.push((start, end));
        }
    }
    let mut literals = Literals {
        calls,
        ranges,
        values: LiteralValues::default(),
    };
    literals.visit_program(program);
    literals.values
}

struct Literals<'a, 'calls> {
    calls: &'calls BTreeSet<Span>,
    ranges: Vec<Span>,
    values: LiteralValues<'a>,
}

impl<'a> Literals<'a, '_> {
    fn sql_input(&mut self, input: &Expression<'_>) {
        match unwrap_ts_wrappers(input) {
            Expression::StringLiteral(literal) => {
                if let Some(text) = literal.value.as_str() {
                    self.values
                        .sql_parts
                        .insert(literal.span.start, super::sql_fingerprint(text));
                }
            }
            Expression::TemplateLiteral(template) => self.sql_template(template, false),
            Expression::TaggedTemplateExpression(tagged) => {
                self.sql_template(&tagged.quasi, is_string_raw_tag_spelling(&tagged.tag));
            }
            _ => {}
        }
    }

    fn insert(&mut self, start: u32, value: Option<&'a str>) {
        let index = self.ranges.partition_point(|(_, end)| *end <= start);
        if let Some(text) = value.filter(|_| {
            self.ranges
                .get(index)
                .is_some_and(|(left, _)| *left <= start)
        }) {
            self.values.text.insert(start, text);
        }
    }

    fn sql_template(&mut self, template: &TemplateLiteral<'_>, raw: bool) {
        let Some(parts) = template
            .quasis
            .iter()
            .map(|part| {
                if raw {
                    Some(part.value.raw.as_str())
                } else {
                    part.value.cooked.and_then(|cooked| cooked.as_str())
                }
            })
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        let mut fingerprint = template_fingerprint(&parts);
        for part in &template.quasis {
            self.values
                .sql_parts
                .insert(part.span.start - 1, std::mem::take(&mut fingerprint));
        }
    }
}

impl<'a> Visit<'a> for Literals<'a, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.calls.contains(&(call.span.start, call.span.end)) {
            let text = fingerprint_text(call)
                .or_else(|| call.arguments.first().and_then(|arg| arg.as_expression()));
            if let Some(text) = text {
                query_text_alternatives(text, |alternative| self.sql_input(alternative));
            }
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_string_literal(&mut self, literal: &StringLiteral<'a>) {
        self.insert(literal.span.start, literal.value.as_str());
    }

    fn visit_tagged_template_expression(&mut self, tagged: &TaggedTemplateExpression<'a>) {
        walk::walk_tagged_template_expression(self, tagged);
        let raw = is_string_raw_tag_spelling(&tagged.tag);
        if self.calls.contains(&(tagged.span.start, tagged.span.end)) {
            self.sql_template(&tagged.quasi, raw);
        }
        if raw {
            for quasi in &tagged.quasi.quasis {
                self.insert(quasi.span.start - 1, Some(quasi.value.raw.as_str()));
            }
        }
    }

    fn visit_template_element(&mut self, quasi: &TemplateElement<'a>) {
        self.insert(
            quasi.span.start - 1,
            quasi.value.cooked.and_then(|cooked| cooked.as_str()),
        );
    }
}

fn template_fingerprint(parts: &[&str]) -> String {
    if let [text] = parts {
        return super::sql_fingerprint(text);
    }
    let lowered: Vec<_> = parts.iter().map(|part| part.to_ascii_lowercase()).collect();
    let mut marker = String::from("__no_mistakes_sql_hole__");
    while lowered.iter().any(|part| part.contains(&marker)) {
        marker.push('_');
    }
    let sql = super::sql_fingerprint(&parts.join(&marker));
    crate::check_ratchet::fingerprint([marker, sql])
}

// Baseline keys must keep the original token selection even when evidence
// recovery learns to handle additional object shapes.
fn fingerprint_text<'a>(call: &'a CallExpression<'a>) -> Option<&'a Expression<'a>> {
    member_query_receiver(call)?;
    let Expression::ObjectExpression(object) =
        unwrap_ts_wrappers(call.arguments.first()?.as_expression()?)
    else {
        return None;
    };
    let mut text = None;
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return None;
        };
        if property.key.is_computed() {
            return None;
        }
        if property
            .key
            .static_name()
            .is_some_and(|name| name == "text")
        {
            if text.is_some() {
                return None;
            }
            text = Some(&property.value);
        }
    }
    text
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
