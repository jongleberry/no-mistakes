use super::Span;
use crate::codebase::postgres::embedded::{is_string_raw_tag_spelling, member_query_text};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    CallExpression, Expression, Program, StringLiteral, TaggedTemplateExpression, TemplateElement,
    TemplateLiteral,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct LiteralValues<'a> {
    pub(super) text: BTreeMap<u32, &'a str>,
    pub(super) sql_parts: BTreeMap<u32, String>,
}

pub(super) fn collect<'a>(program: &Program<'a>, calls: &BTreeSet<Span>) -> LiteralValues<'a> {
    let mut end = 0;
    let mut ranges = Vec::new();
    for &(start, stop) in calls {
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
        let mut fingerprint = super::sql_fingerprint(&parts.join("$0"));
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
            let input = member_query_text(call).or_else(|| call.arguments.first()?.as_expression());
            match input.map(unwrap_ts_wrappers) {
                Some(Expression::StringLiteral(literal)) => {
                    if let Some(text) = literal.value.as_str() {
                        self.values
                            .sql_parts
                            .insert(literal.span.start, super::sql_fingerprint(text));
                    }
                }
                Some(Expression::TemplateLiteral(template)) => self.sql_template(template, false),
                Some(Expression::TaggedTemplateExpression(tagged)) => {
                    self.sql_template(&tagged.quasi, is_string_raw_tag_spelling(&tagged.tag))
                }
                _ => {}
            }
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_string_literal(&mut self, literal: &StringLiteral<'a>) {
        self.insert(literal.span.start, literal.value.as_str());
    }

    fn visit_tagged_template_expression(&mut self, tagged: &TaggedTemplateExpression<'a>) {
        walk::walk_tagged_template_expression(self, tagged);
        if is_string_raw_tag_spelling(&tagged.tag) {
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
