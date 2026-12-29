use super::{bindings::SuiteUse, computed::SuiteOptions, project_base, UrlVisitor};
use oxc_ast::ast::{Argument, BindingPattern, CallExpression};
use project_base::{ProjectPage, Receiver};

impl UrlVisitor<'_, '_> {
    // Suites nest, but each URL belongs to just the innermost test or hook.
    pub(super) fn occurrence_path(&self) -> Vec<u32> {
        let mut path = self.suite_path.clone();
        path.extend(self.pending_owner);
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
        // Tests take a title before the callback. A callback alone can be a
        // hook, but an ordinary helper like inDialog(fn) inherits its caller.
        if index == 0
            && crate::test_calls::registration::Registration::bound(call)
                .and_then(|reg| reg.hook(call))
                .is_none()
        {
            return false;
        }
        self.project_page = bound_page(call, index, &self.fixture_writes);
        self.pending_owner = None;
        let Receiver::Pending(id) = receiver else {
            return false;
        };
        self.pending_owner = Some(call.span.start);
        self.test_bindings.uses.push(SuiteUse {
            receiver: self.scope.symbol_name(id).to_owned(),
            registration: true,
            factory_receiver: false,
            static_options: false,
            native: false,
            bare_import: false,
            withheld: true,
            argument: SuiteOptions::Inherit,
            conditional: false,
            suite_path: self.occurrence_path(),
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
