use super::ast::{collect_bindings, default_export_object};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared::{self, PropertyLookup};
use no_mistakes_playwright::playwright_config::DeviceNames;
use oxc_ast::ast::{Expression, ObjectExpression, Program, RegExpFlags};
use regex::{Regex, RegexBuilder};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NamedVerdict {
    Included,
    Excluded,
    Uncertain,
}

#[derive(Clone)]
enum ExportFilter {
    Names(BTreeSet<String>),
    Regex(Regex),
}

impl ExportFilter {
    fn matches(&self, name: &str) -> bool {
        match self {
            Self::Names(names) => names.contains(name),
            Self::Regex(regex) => regex.is_match(name),
        }
    }
}

#[derive(Clone)]
enum FilterState {
    None,
    Known(ExportFilter),
    Ambiguous,
}

#[derive(Clone)]
pub(super) struct StoryMeta {
    include: FilterState,
    exclude: FilterState,
}

impl StoryMeta {
    pub(super) fn opaque() -> Self {
        Self {
            include: FilterState::Ambiguous,
            exclude: FilterState::Ambiguous,
        }
    }

    pub(super) fn evaluate_named(&self, name: &str) -> NamedVerdict {
        if let FilterState::Known(include) = &self.include {
            if !include.matches(name) {
                return NamedVerdict::Excluded;
            }
        }
        if let FilterState::Known(exclude) = &self.exclude {
            if exclude.matches(name) {
                return NamedVerdict::Excluded;
            }
        }
        if matches!(self.include, FilterState::Ambiguous)
            || matches!(self.exclude, FilterState::Ambiguous)
        {
            return NamedVerdict::Uncertain;
        }
        NamedVerdict::Included
    }
}

pub(super) fn parse(program: &Program<'_>, source: &str) -> StoryMeta {
    let (bindings, written) = collect_bindings(program);
    let Some(object) = default_export_object(program, &bindings, &written, false) else {
        return StoryMeta::opaque();
    };
    StoryMeta {
        include: extract_filter(object, "includeStories", source, &bindings, &written),
        exclude: extract_filter(object, "excludeStories", source, &bindings, &written),
    }
}

fn extract_filter(
    object: &ObjectExpression<'_>,
    key: &str,
    source: &str,
    bindings: &BTreeMap<String, &Expression<'_>>,
    written: &BTreeSet<String>,
) -> FilterState {
    let devices = DeviceNames::default();
    match shared::property_lookup_literal_deep(object, key, bindings, written, &devices) {
        PropertyLookup::Missing => FilterState::None,
        PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
            FilterState::Ambiguous
        }
        PropertyLookup::Value(expr) => parse_filter_expr(expr, source, bindings, written),
    }
}

fn parse_filter_expr(
    expr: &Expression<'_>,
    source: &str,
    bindings: &BTreeMap<String, &Expression<'_>>,
    written: &BTreeSet<String>,
) -> FilterState {
    let resolve = |e| unwrap_ts_wrappers(shared::expression_value(e, bindings));
    match resolve(expr) {
        Expression::ArrayExpression(array) => {
            let mut names = BTreeSet::new();
            for element in &array.elements {
                let Some(item) = element.as_expression() else {
                    return FilterState::Ambiguous;
                };
                let Some(name) = shared::optional_string(resolve(item), source) else {
                    return FilterState::Ambiguous;
                };
                names.insert(name);
            }
            FilterState::Known(ExportFilter::Names(names))
        }
        Expression::RegExpLiteral(re) => {
            let flags = re.regex.flags;
            if flags.intersects(RegExpFlags::G | RegExpFlags::Y | RegExpFlags::V) {
                return FilterState::Ambiguous;
            }
            RegexBuilder::new(re.regex.pattern.text.as_str())
                .case_insensitive(flags.contains(RegExpFlags::I))
                .multi_line(flags.contains(RegExpFlags::M))
                .dot_matches_new_line(flags.contains(RegExpFlags::S))
                .build()
                .map_or(FilterState::Ambiguous, |regex| {
                    FilterState::Known(ExportFilter::Regex(regex))
                })
        }
        Expression::Identifier(id) if id.name == "undefined" && !written.contains("undefined") => {
            FilterState::None
        }
        _ => FilterState::Ambiguous,
    }
}
