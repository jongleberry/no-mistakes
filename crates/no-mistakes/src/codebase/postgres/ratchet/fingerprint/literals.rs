use super::Span;
use oxc_ast::ast::{Program, StringLiteral, TemplateElement};
use oxc_ast_visit::Visit;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn collect<'a>(program: &Program<'a>, calls: &BTreeSet<Span>) -> BTreeMap<u32, &'a str> {
    let mut end = 0;
    let mut ranges = Vec::new();
    for &(start, stop) in calls {
        if stop > end {
            end = stop;
            ranges.push((start, end));
        }
    }
    let mut literals = Literals {
        ranges,
        values: BTreeMap::new(),
    };
    literals.visit_program(program);
    literals.values
}

struct Literals<'a> {
    ranges: Vec<Span>,
    values: BTreeMap<u32, &'a str>,
}

impl<'a> Literals<'a> {
    fn insert(&mut self, start: u32, value: Option<&'a str>) {
        let index = self.ranges.partition_point(|(_, end)| *end <= start);
        if let Some(text) = value.filter(|_| {
            self.ranges
                .get(index)
                .is_some_and(|(left, _)| *left <= start)
        }) {
            self.values.insert(start, text);
        }
    }
}

impl<'a> Visit<'a> for Literals<'a> {
    fn visit_string_literal(&mut self, literal: &StringLiteral<'a>) {
        self.insert(literal.span.start, literal.value.as_str());
    }

    fn visit_template_element(&mut self, quasi: &TemplateElement<'a>) {
        self.insert(
            quasi.span.start - 1,
            quasi.value.cooked.and_then(|cooked| cooked.as_str()),
        );
    }
}
