use super::status_visitor::StatusAwareVisitor;
use super::text_locator_calls::extract_text_locator_call;
use crate::facts::text::PlaywrightTextLocator;
use crate::playwright_tests::{self, registration::Registration};
use crate::playwright_urls;
use no_mistakes_ts_analysis::text::byte_offset_to_line;
use oxc_ast::ast::CallExpression;
use oxc_ast_visit::Visit;

impl StatusAwareVisitor<'_> for PlaywrightTextLocatorVisitor<'_> {
    fn current_status(&self) -> playwright_tests::TestStatus {
        self.status
    }

    fn with_branch_status(
        &mut self,
        status: playwright_tests::TestStatus,
        visit: impl FnOnce(&mut Self),
    ) {
        self.with_status(status, visit);
    }
}

#[cfg(test)]
mod tests;

pub fn extract_playwright_text_locator_occurrences_from_program(
    program: &oxc_ast::ast::Program<'_>,
    _source: &str,
) -> Vec<playwright_tests::TestOccurrence<PlaywrightTextLocator>> {
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program);
    text_locators_with_semantic(program, &built.semantic)
}

pub fn text_locators_with_semantic(
    program: &oxc_ast::ast::Program<'_>,
    semantic: &oxc_semantic::Semantic<'_>,
) -> Vec<playwright_tests::TestOccurrence<PlaywrightTextLocator>> {
    with_registrations(program, semantic, &[])
}

pub fn with_registrations(
    program: &oxc_ast::ast::Program<'_>,
    semantic: &oxc_semantic::Semantic<'_>,
    uses: &[playwright_urls::SuiteUse],
) -> Vec<playwright_tests::TestOccurrence<PlaywrightTextLocator>> {
    let pending = uses
        .iter()
        .filter(|usage| usage.registration)
        .filter_map(|usage| usage.suite_path.last().copied())
        .collect();
    // Match the URL visitor’s suite receivers so fixture aliases share its test identity.
    let (bindings, _) = playwright_urls::test_bindings(program);
    let mut visitor = PlaywrightTextLocatorVisitor {
        semantic,
        bindings,
        pending,
        registration_path: Vec::new(),
        status: playwright_tests::TestStatus::Active,
        annotation_status: playwright_tests::TestStatus::Active,
        locators: Vec::new(),
        current_test_name: None,
        current_scope: playwright_tests::TestOccurrenceScope::File,
        describe_stack: Vec::new(),
    };
    visitor.visit_program(program);
    playwright_tests::dedup_occurrences_by_identity(&mut visitor.locators);
    visitor.locators
}

struct PlaywrightTextLocatorVisitor<'a> {
    bindings: playwright_urls::Receivers,
    pending: std::collections::HashSet<u32>,
    registration_path: Vec<u32>,
    semantic: &'a oxc_semantic::Semantic<'a>,
    status: playwright_tests::TestStatus,
    annotation_status: playwright_tests::TestStatus,
    locators: Vec<playwright_tests::TestOccurrence<PlaywrightTextLocator>>,
    current_test_name: Option<String>,
    current_scope: playwright_tests::TestOccurrenceScope,
    describe_stack: Vec<String>,
}

impl<'ast> Visit<'ast> for PlaywrightTextLocatorVisitor<'_> {
    fn visit_variable_declarator(&mut self, declaration: &oxc_ast::ast::VariableDeclarator<'ast>) {
        self.bindings
            .remember_declaration(declaration, self.semantic.scoping(), None);
        oxc_ast_visit::walk::walk_variable_declarator(self, declaration);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'ast>) {
        if let Some(locator) = extract_text_locator_call(call, self.semantic) {
            self.locators.push(playwright_tests::TestOccurrence {
                suite_path: self.registration_path.clone(),
                value: locator,
                status: self.status.merge(self.annotation_status),
                scope: self.current_scope,
                test_name: self.current_test_name.clone(),
                describe_path: self.describe_stack.clone(),
                line: byte_offset_to_line(self.semantic.source_text(), call.span.start as usize),
            });
        }

        let bound = playwright_urls::project_test(call, &self.bindings, self.semantic.scoping());
        let named = playwright_tests::test_callback_traversal(call, self.annotation_status);
        let pending = !bound
            && named.is_none()
            && self.current_scope == playwright_tests::TestOccurrenceScope::File
            && self.pending.contains(&call.span.start);
        let registration = (bound || pending)
            .then(|| Registration::bound(call))
            .flatten();
        let traversal = registration
            .as_ref()
            .and_then(|reg| reg.callback(call, self.annotation_status))
            .or(named);
        if let Some((callback_index, callback_status)) = traversal {
            self.with_registration(call, pending, |visitor| {
                visitor.visit_playwright_callback(
                    call,
                    callback_index,
                    callback_status,
                    registration.as_ref(),
                );
            });
            return;
        }

        let callback_index = playwright_tests::callback_argument_index(call);
        if let Some(status) = registration
            .as_ref()
            .and_then(|reg| reg.annotation(call))
            .or_else(|| playwright_tests::annotation_status_for_call(call))
        {
            let status = playwright_tests::merge_annotation_status(self.status, status);
            self.annotation_status =
                playwright_tests::merge_annotation_status(self.annotation_status, status);
            for (index, argument) in call.arguments.iter().enumerate() {
                if Some(index) != callback_index {
                    self.visit_argument(argument);
                }
            }
            return;
        }
        if let Some((callback_index, hook_kind)) = registration
            .as_ref()
            .and_then(|reg| reg.hook(call))
            .or_else(|| playwright_tests::hook_callback(call))
        {
            self.with_registration(call, pending, |visitor| {
                visitor.visit_hook_callback(call, callback_index, hook_kind);
            });
            return;
        }
        oxc_ast_visit::walk::walk_call_expression(self, call);
    }

    fn visit_if_statement(&mut self, statement: &oxc_ast::ast::IfStatement<'ast>) {
        self.visit_if_with_status(statement);
    }

    fn visit_conditional_expression(
        &mut self,
        expression: &oxc_ast::ast::ConditionalExpression<'ast>,
    ) {
        self.visit_conditional_with_status(expression);
    }

    fn visit_logical_expression(&mut self, expression: &oxc_ast::ast::LogicalExpression<'ast>) {
        self.visit_logical_with_status(expression);
    }
}

impl PlaywrightTextLocatorVisitor<'_> {
    fn with_registration(
        &mut self,
        call: &CallExpression<'_>,
        pending: bool,
        visit: impl FnOnce(&mut Self),
    ) {
        if pending {
            self.registration_path.push(call.span.start);
        }
        visit(self);
        if pending {
            self.registration_path.pop();
        }
    }
}

mod callbacks;
