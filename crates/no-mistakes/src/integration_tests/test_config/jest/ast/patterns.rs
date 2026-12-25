use super::{shared, unwrap_ts_wrappers, JestRawOptions};
use crate::codebase::ts_source::line_number;
use crate::integration_tests::runner_config::record_unresolved_jest_config;
use oxc_ast::ast::{ArrayExpressionElement, Expression};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

struct PatternCollector<'a> {
    key: &'a str,
    bindings: &'a BTreeMap<String, &'a Expression<'a>>,
    source: &'a str,
    path: &'a Path,
    active_arrays: BTreeSet<u32>,
    values: Vec<String>,
    lines: BTreeMap<String, (PathBuf, u32)>,
    has_dynamic: bool,
}

impl<'a> PatternCollector<'a> {
    fn collect(&mut self, expr: &'a Expression<'a>, require_array: bool) {
        let resolved = unwrap_ts_wrappers(shared::expression_value(expr, self.bindings));
        let line = line_number(self.source, expr.span().start) as u32;
        if let Expression::ArrayExpression(array) = resolved {
            if !self.active_arrays.insert(array.span.start) {
                self.has_dynamic = true;
                record_unresolved_jest_config(self.path, line);
                return;
            }
            for item in &array.elements {
                if let ArrayExpressionElement::SpreadElement(spread) = item {
                    self.collect(&spread.argument, true);
                } else if let Some(item) = item.as_expression() {
                    self.collect(item, false);
                } else {
                    self.has_dynamic = true;
                    record_unresolved_jest_config(self.path, line);
                }
            }
            self.active_arrays.remove(&array.span.start);
            return;
        }
        let text = if require_array {
            None
        } else if self.key == "testRegex" {
            super::super::ast_extract::extract_regex_pattern(resolved, self.source)
        } else {
            shared::optional_string(resolved, self.source)
        };
        if let Some(text) = text {
            if self.key == "testMatch" {
                let pattern_line = line_number(self.source, resolved.span().start) as u32;
                let norm = super::super::test_match::normalize_pattern(&text);
                self.lines
                    .entry(norm)
                    .or_insert((self.path.to_path_buf(), pattern_line));
            }
            self.values.push(text);
        } else {
            self.has_dynamic = true;
            record_unresolved_jest_config(self.path, line);
        }
    }
}

pub(super) fn apply(
    key: &str,
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    path: &Path,
    options: &mut JestRawOptions,
) {
    let mut collector = PatternCollector {
        key,
        bindings,
        source,
        path,
        active_arrays: BTreeSet::new(),
        values: Vec::new(),
        lines: BTreeMap::new(),
        has_dynamic: false,
    };
    collector.collect(value, key != "testRegex");
    let line = line_number(source, value.span().start) as u32;
    let unread = collector.has_dynamic.then_some((path, line));
    match key {
        "testMatch" => {
            options.test_match = Some(collector.values);
            options.test_match_lines = collector.lines;
            options.test_match_has_dynamic = collector.has_dynamic;
            options.set_unread("testMatch", unread);
        }
        "testRegex" => {
            options.test_regex = Some(collector.values);
            options.test_regex_has_dynamic = collector.has_dynamic;
            options.set_unread("testRegex", unread);
        }
        _ => options.test_path_ignore_patterns = Some(collector.values),
    }
}
