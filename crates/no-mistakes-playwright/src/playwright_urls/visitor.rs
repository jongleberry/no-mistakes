use crate::playwright_tests;
use oxc_ast::ast::{
    CallExpression, ConditionalExpression, IfStatement, LogicalExpression, Program,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::HashMap;

mod bindings;
mod calls;
mod context;

mod fixture_writes;
mod project_base;
use bindings::{test_bindings, Receivers};
pub use bindings::{SuiteArgument, SuiteUse};
use project_base::{may_override_base, project_test};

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
    project_page: Option<project_base::ProjectPage>,
    project_bindings: Receivers,
    fixture_writes: fixture_writes::Writes,
    test_bindings: Receivers,
}

impl<'a> Visit<'a> for UrlVisitor<'a, '_> {
    fn visit_variable_declarator(&mut self, declaration: &oxc_ast::ast::VariableDeclarator<'a>) {
        use oxc_ast::ast::{BindingPattern, Expression};
        if let BindingPattern::BindingIdentifier(binding) = &declaration.id {
            if let Some(value) = declaration
                .init
                .as_ref()
                .map(Expression::get_inner_expression)
            {
                if let Some(id) = binding.symbol_id.get() {
                    self.test_bindings.remember(id, value, self.scope);
                }
                let classify = |bindings: &Receivers, inherit| {
                    project_base::derived_test(value, bindings, self.scope, inherit)
                };
                if classify(&self.test_bindings, false) {
                    if classify(&self.project_bindings, true) {
                        self.project_bindings.direct.extend(binding.symbol_id.get());
                    }
                    self.test_bindings.direct.extend(binding.symbol_id.get());
                }
            }
        }
        walk::walk_variable_declarator(self, declaration);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let registration = project_test(call, &self.test_bindings, self.scope)
            .then(|| playwright_tests::registration::Registration::bound(call))
            .flatten();
        let suite = registration.as_ref().is_some_and(|reg| reg.suite())
            || project_base::imported_suite(call, &self.test_bindings, self.scope);
        if suite {
            self.suite_path.push(call.span.start);
        }
        let start = self.urls.len();
        let inherited = self.has_base_override;
        // An imported fixture may register the callback under any local name.
        // Establish the receiver before the status visitor looks for "test".
        let outer = self.project_page.clone();
        if let Some(index) = playwright_tests::callback_argument_index(call) {
            // A step or helper may close over the outer page. The symbol
            // check at goto rejects any shadowing parameter in that callback.
            if let Some(page) = project_base::bound_page(
                call,
                &self.project_bindings,
                self.scope,
                index,
                &self.fixture_writes,
            ) {
                self.project_page = Some(page);
            }
        }
        self.collect_call_urls(call);
        if !self.visit_test_callback_call(call, registration.as_ref())
            && !self.visit_hook_callback_call(call, registration.as_ref())
            && !self.visit_annotation_call(call, registration.as_ref())
        {
            walk::walk_call_expression(self, call);
        }
        self.project_page = outer;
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
    extract_with_static_templates(
        program,
        source,
        navigation_helpers,
        &templates,
        built.semantic.scoping(),
        &mut Vec::new(),
    )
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
        has_base_override: project_bindings.is_empty(),
        project_page: None,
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
