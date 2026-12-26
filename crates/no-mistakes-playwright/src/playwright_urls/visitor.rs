use crate::playwright_tests;
use oxc_ast::ast::{
    CallExpression, ConditionalExpression, IfStatement, LogicalExpression, Program,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::HashMap;

mod calls;
mod context;
fn may_override_base(call: &CallExpression<'_>) -> bool {
    use super::callee::callee_is_member_named;
    use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
    use oxc_ast::ast::{Argument, ObjectPropertyKind};

    if ["newPage", "newContext", "launchPersistentContext"]
        .iter()
        .any(|name| callee_is_member_named(&call.callee, name))
    {
        return true;
    }
    if !callee_is_member_named(&call.callee, "use")
        && !callee_is_member_named(&call.callee, "extend")
    {
        return false;
    }
    let Some(Argument::ObjectExpression(options)) = call.arguments.first() else {
        return true;
    };
    options.properties.iter().any(|entry| match entry {
        ObjectPropertyKind::ObjectProperty(property) => {
            static_property_key_name(&property.key).is_none_or(|name| name == "baseURL")
        }
        _ => true,
    })
}

pub(super) struct UrlVisitor<'a, 'h> {
    pub source: &'a str,
    pub static_templates: &'h no_mistakes_ts_facts::fx::FxHashMap<u32, String>,
    pub navigation_helpers: &'h [String],
    pub static_zero_arg_paths: &'h HashMap<String, Vec<String>>,
    pub status: playwright_tests::TestStatus,
    pub annotation_status: playwright_tests::TestStatus,
    pub urls: Vec<playwright_tests::TestOccurrence<String>>,
    pub current_test_name: Option<String>,
    pub current_scope: playwright_tests::TestOccurrenceScope,
    pub describe_stack: Vec<String>,
    has_base_override: bool,
}

impl<'a> Visit<'a> for UrlVisitor<'a, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.collect_call_urls(call);
        if self.visit_test_callback_call(call) || self.visit_hook_callback_call(call) {
            return;
        }
        if self.visit_annotation_call(call) {
            return;
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_if_statement(&mut self, statement: &IfStatement<'a>) {
        self.visit_expression(&statement.test);
        let status = playwright_tests::status_for_if_branch(self.status);
        self.with_status(status, |visitor| {
            visitor.visit_statement(&statement.consequent);
            if let Some(alternate) = &statement.alternate {
                visitor.visit_statement(alternate);
            }
        });
    }

    fn visit_conditional_expression(&mut self, expression: &ConditionalExpression<'a>) {
        self.visit_expression(&expression.test);
        let status = playwright_tests::status_for_if_branch(self.status);
        self.with_status(status, |visitor| {
            visitor.visit_expression(&expression.consequent);
            visitor.visit_expression(&expression.alternate);
        });
    }

    fn visit_logical_expression(&mut self, expression: &LogicalExpression<'a>) {
        self.visit_expression(&expression.left);
        let status = playwright_tests::status_for_if_branch(self.status);
        self.with_status(status, |visitor| {
            visitor.visit_expression(&expression.right);
        });
    }
}

pub fn extract_playwright_url_occurrences_from_program(
    program: &Program<'_>,
    source: &str,
    navigation_helpers: &[String],
) -> Vec<playwright_tests::TestOccurrence<String>> {
    let static_templates = super::constants::static_templates(program);
    extract_with_static_templates(program, source, navigation_helpers, &static_templates)
}

pub fn extract_with_static_templates(
    program: &Program<'_>,
    source: &str,
    navigation_helpers: &[String],
    static_templates: &no_mistakes_ts_facts::fx::FxHashMap<u32, String>,
) -> Vec<playwright_tests::TestOccurrence<String>> {
    let static_zero_arg_paths = super::statics::collect_static_zero_arg_paths(source);
    let mut visitor = UrlVisitor {
        source,
        static_templates,
        navigation_helpers,
        static_zero_arg_paths: &static_zero_arg_paths,
        status: playwright_tests::TestStatus::Active,
        annotation_status: playwright_tests::TestStatus::Active,
        urls: Vec::new(),
        current_test_name: None,
        current_scope: playwright_tests::TestOccurrenceScope::File,
        describe_stack: Vec::new(),
        has_base_override: false,
    };
    visitor.visit_program(program);
    if visitor.has_base_override {
        visitor
            .urls
            .retain(|raw| !crate::url::relative_goto(&raw.value));
    }
    playwright_tests::dedup_occurrences_by_identity(&mut visitor.urls);
    visitor.urls
}
