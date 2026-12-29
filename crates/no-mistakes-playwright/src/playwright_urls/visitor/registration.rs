use super::{bindings::SuiteUse, computed::SuiteOptions, project_base, UrlVisitor};
use oxc_ast::ast::{Argument, BindingPattern, CallExpression};
use project_base::{ProjectPage, Receiver};

impl UrlVisitor<'_, '_> {
    pub(super) fn pending_owner(&self) -> Option<u32> {
        self.callbacks.last().and_then(|(owner, _)| *owner)
    }

    // A helper may capture a page even when it takes its own arguments.
    // A native registration always starts a new fixture scope.
    pub(super) fn page_owner(&self, call: &CallExpression<'_>) -> Option<Option<u32>> {
        for (owner, page) in self.callbacks.iter().rev() {
            if page
                .as_ref()
                .is_some_and(|page| page.opens(call, self.scope))
            {
                return Some(*owner);
            }
            if owner.is_none() {
                break;
            }
        }
        None
    }

    // Suites nest, but each URL belongs to just the innermost test or hook.
    pub(super) fn occurrence_path(&self, owner: Option<u32>) -> Vec<u32> {
        let mut path = self.suite_path.clone();
        path.extend(owner);
        path
    }

    pub(super) fn enter_registration(&mut self, call: &CallExpression<'_>) -> bool {
        let Some(index) = crate::playwright_tests::callback_argument_index(call) else {
            return false;
        };
        let Some(receiver) = project_base::receiver(
            call,
            &self.project_bindings,
            &self.test_bindings,
            self.scope,
        ) else {
            return false;
        };
        use crate::test_calls::{registration::Registration, HookKind, TestOccurrenceScope};
        let hook = Registration::bound(call).and_then(|reg| reg.hook(call));
        if index == 0 && hook.is_none() {
            return false;
        }
        let page = bound_page(call, index, &self.fixture_writes);
        let Receiver::Pending(id) = receiver else {
            self.callbacks.push((None, page));
            return false;
        };
        let parent_registration = self.pending_owner();
        self.callbacks.push((Some(call.span.start), page));
        let callback_scope = match hook {
            Some((_, HookKind::Setup)) => TestOccurrenceScope::Hook,
            Some((_, HookKind::Teardown)) => TestOccurrenceScope::TeardownHook,
            None => TestOccurrenceScope::Test,
        };
        self.test_bindings.uses.push(SuiteUse {
            receiver: self.scope.symbol_name(id).to_owned(),
            registration: true,
            fallback_test: project_base::project_test(call, &self.test_bindings, self.scope),
            hook: hook
                .and_then(|_| project_base::option_method(call))
                .map(str::to_owned),
            parent_registration,
            callback_scope,
            test_name: (callback_scope == TestOccurrenceScope::Test)
                .then(|| Registration::name(call))
                .flatten(),
            factory_receiver: false,
            static_options: false,
            native: false,
            bare_import: false,
            withheld: true,
            argument: SuiteOptions::Inherit,
            conditional: false,
            suite_path: self.occurrence_path(self.pending_owner()),
            affected_statuses: Vec::new(),
            line: no_mistakes_ts_analysis::text::byte_offset_to_line(
                self.source,
                call.span.start as usize,
            ),
        });
        true
    }
}

fn bound_page(
    call: &CallExpression<'_>,
    index: usize,
    writes: &super::fixture_writes::Writes,
) -> Option<ProjectPage> {
    use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
    let params = match call.arguments.get(index)? {
        Argument::ArrowFunctionExpression(arrow) => &arrow.params,
        Argument::FunctionExpression(function) => &function.params,
        _ => return None,
    };
    match &params.items.first()?.pattern {
        BindingPattern::BindingIdentifier(id) => id
            .symbol_id
            .get()
            .filter(|id| !writes.contains(id))
            .map(ProjectPage::Fixtures),
        BindingPattern::ObjectPattern(object) => object.properties.iter().find_map(|prop| {
            let BindingPattern::BindingIdentifier(local) = &prop.value else {
                return None;
            };
            if static_property_key_name(&prop.key).as_deref() != Some("page") {
                return None;
            }
            local.symbol_id.get().map(ProjectPage::Destructured)
        }),
        _ => None,
    }
}
