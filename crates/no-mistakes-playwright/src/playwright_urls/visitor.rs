use crate::playwright_tests;
use oxc_ast::ast::{
    CallExpression, ConditionalExpression, IfStatement, LogicalExpression, Program,
    SimpleAssignmentTarget, Statement, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::HashMap;

mod bindings;
mod calls;
pub mod computed;
mod context;
mod fixture_writes;
mod helper;
mod native;
mod registration;
mod variables;
pub use fixture_writes::option_writes;
mod project_base;
pub use bindings::SuiteUse;
pub(crate) use bindings::{test_bindings, Receivers};
use project_base::may_override_base;
pub(crate) use project_base::project_test;

pub(super) struct UrlVisitor<'a, 'h> {
    pub source: &'a str,
    scope: &'h oxc_semantic::Scoping,
    pub static_templates: &'h no_mistakes_ts_facts::fx::FxHashMap<oxc_span::Span, String>,
    pub navigation_helpers: &'h [String],
    pub static_zero_arg_paths: &'h HashMap<String, Vec<String>>,
    pub status: playwright_tests::TestStatus,
    pub annotation_status: playwright_tests::TestStatus,
    pub urls: Vec<playwright_tests::TestOccurrence<String>>,
    pub current_test_name: Option<String>,
    pub current_scope: playwright_tests::TestOccurrenceScope,
    suite_path: Vec<u32>,
    pub describe_stack: Vec<String>,
    has_base_override: bool,
    callbacks: Vec<registration::Callback>,
    native_pages: native::NativePages,
    project_bindings: Receivers,
    fixture_writes: fixture_writes::Writes,
    test_bindings: Receivers,
}

impl<'a> Visit<'a> for UrlVisitor<'a, '_> {
    fn visit_statements(&mut self, statements: &oxc_allocator::Vec<'a, Statement<'a>>) {
        self.test_bindings
            .computed
            .declarations(statements, self.scope);
        walk::walk_statements(self, statements);
    }

    fn visit_variable_declarator(&mut self, node: &VariableDeclarator<'a>) {
        self.test_bindings
            .remember_declaration(node, self.scope, Some(&mut self.project_bindings));
        self.native_pages.remember(node, self.scope);
        walk::walk_variable_declarator(self, node);
    }

    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let Some(id) = variables::written_symbol(target, self.scope) {
            self.test_bindings.computed.write(id);
        }
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let depth = self.callbacks.len();
        let pending = self.enter_registration(call);
        let registration = (pending || project_test(call, &self.test_bindings, self.scope))
            .then(|| playwright_tests::registration::Registration::bound(call))
            .flatten();
        let suite = registration.as_ref().is_some_and(|reg| reg.suite())
            || project_base::imported_suite(call, &self.test_bindings, self.scope);
        if suite {
            self.suite_path.push(call.span.start);
        }
        let start = self.urls.len();
        let inherited = self.has_base_override;
        self.collect_call_urls(call);
        if !self.visit_test_callback_call(call, registration.as_ref())
            && !self.visit_hook_callback_call(call, registration.as_ref())
            && !self.visit_annotation_call(call, registration.as_ref())
        {
            walk::walk_call_expression(self, call);
        }
        self.callbacks.truncate(depth);
        if suite {
            self.suite_path.pop();
            if self.has_base_override {
                self.urls
                    .extract_if(start.., |raw| crate::url::relative_goto(&raw.value))
                    .for_each(drop);
            }
            self.has_base_override = inherited;
        }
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
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program);
    let templates = super::constants::static_templates_from_semantic(&built.semantic);
    let mut uses = Vec::new();
    let mut urls = extract_with_static_templates(
        program,
        source,
        navigation_helpers,
        &templates,
        built.semantic.scoping(),
        &mut uses,
    );
    // Standalone callers have no module graph to verify fixture imports.
    urls.retain(|url| {
        !crate::url::relative_goto(&url.value)
            || !uses
                .iter()
                .any(|u| u.withheld && url.suite_path.starts_with(&u.suite_path))
    });
    let owners = super::RegistrationOwners::new(&uses, |_| None);
    for url in &mut urls {
        owners.apply(url);
    }
    urls
}

pub fn extract_with_static_templates(
    program: &Program<'_>,
    source: &str,
    navigation_helpers: &[String],
    static_templates: &no_mistakes_ts_facts::fx::FxHashMap<oxc_span::Span, String>,
    scope: &oxc_semantic::Scoping,
    uses: &mut Vec<SuiteUse>,
) -> Vec<playwright_tests::TestOccurrence<String>> {
    let static_zero_arg_paths = super::statics::collect_static_zero_arg_paths(source);
    let (test_bindings, project_bindings) = test_bindings(program);
    let mut visitor = UrlVisitor {
        source,
        scope,
        static_templates,
        navigation_helpers,
        static_zero_arg_paths: &static_zero_arg_paths,
        status: playwright_tests::TestStatus::Active,
        annotation_status: playwright_tests::TestStatus::Active,
        urls: Vec::new(),
        current_test_name: None,
        current_scope: playwright_tests::TestOccurrenceScope::File,
        describe_stack: Vec::new(),
        suite_path: Vec::new(),
        has_base_override: false,
        callbacks: Vec::new(),
        native_pages: native::NativePages::default(),
        project_bindings,
        fixture_writes: fixture_writes::collect(program, scope),
        test_bindings,
    };
    visitor.visit_program(program);
    *uses = visitor.test_bindings.uses;
    if visitor.has_base_override {
        visitor
            .urls
            .retain(|raw| !crate::url::relative_goto(&raw.value));
    }
    playwright_tests::dedup_occurrences_by_identity(&mut visitor.urls);
    visitor.urls
}
