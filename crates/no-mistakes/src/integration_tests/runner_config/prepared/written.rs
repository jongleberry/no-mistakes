//! Broad checks retain default test names when a config delegates to other
//! files or cannot be fully read. Only direct test fields can narrow that
//! fallback. Nested suites have separate matchers and coverage has none.

use crate::codebase::testing_analysis::integration::WrittenPatterns;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared::{optional_string, property_key_name};
use oxc_ast::ast::{Expression, ObjectProperty, ObjectPropertyKind, Program};
use oxc_ast_visit::{walk, Visit};

pub(super) fn patterns(program: &Program<'_>, source: &str) -> WrittenPatterns {
    let mut visitor = TestOptions {
        source,
        patterns: WrittenPatterns::default(),
    };
    visitor.visit_program(program);
    visitor.patterns
}

struct TestOptions<'s> {
    source: &'s str,
    patterns: WrittenPatterns,
}

impl<'a> Visit<'a> for TestOptions<'_> {
    fn visit_object_property(&mut self, property: &ObjectProperty<'a>) {
        if property_key_name(&property.key).as_deref() != Some("test") {
            walk::walk_object_property(self, property);
            return;
        }
        let Expression::ObjectExpression(options) = unwrap_ts_wrappers(&property.value) else {
            return;
        };
        for entry in &options.properties {
            let ObjectPropertyKind::ObjectProperty(entry) = entry else {
                continue;
            };
            match property_key_name(&entry.key).as_deref() {
                Some("projects") => self.visit_expression(&entry.value),
                Some("include") => self
                    .patterns
                    .include
                    .extend(literals(&entry.value, self.source)),
                Some("exclude") => self
                    .patterns
                    .exclude
                    .extend(literals(&entry.value, self.source)),
                _ => {}
            }
        }
    }
}

fn literals(value: &Expression<'_>, source: &str) -> Vec<String> {
    let value = unwrap_ts_wrappers(value);
    if let Expression::ArrayExpression(array) = value {
        array
            .elements
            .iter()
            .filter_map(|item| optional_string(unwrap_ts_wrappers(item.as_expression()?), source))
            .collect()
    } else {
        optional_string(value, source).into_iter().collect()
    }
}
