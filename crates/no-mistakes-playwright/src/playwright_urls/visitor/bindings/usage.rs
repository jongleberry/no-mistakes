use super::super::{computed::SuiteOptions, may_override_base, UrlVisitor};
use super::stable_symbol;

#[derive(Clone, PartialEq, Eq)]
pub struct SuiteUse {
    pub registration: bool,
    pub at_file_scope: bool,
    pub fixture_callback: bool,
    pub hook: Option<String>,
    pub parent_registration: Option<u32>,
    pub test_name: Option<String>,
    pub callback_scope: crate::test_calls::TestOccurrenceScope,
    pub static_options: bool,
    pub receiver: String,
    pub native: bool,
    pub factory_receiver: bool,
    pub bare_import: bool,
    pub withheld: bool,
    pub argument: SuiteOptions,
    pub conditional: bool,
    pub suite_path: Vec<u32>,
    pub line: u32,
    pub affected_statuses: Vec<crate::test_calls::TestStatus>,
}

impl SuiteUse {
    pub fn affects(&self, policy: crate::test_calls::TestPolicy) -> bool {
        self.affected_statuses.is_empty()
            || self
                .affected_statuses
                .iter()
                .any(|status| policy.allows(*status))
    }

    pub fn label(&self) -> String {
        if self.registration {
            format!("the fixture chain for {}", self.receiver)
        } else {
            format!("{}.use", self.receiver)
        }
    }
}

fn receiver_name(
    value: &oxc_ast::ast::Expression<'_>,
    scope: &oxc_semantic::Scoping,
) -> Option<String> {
    if let Some(id) = stable_symbol(value, scope) {
        return Some(scope.symbol_name(id).to_string());
    }
    let member = value.as_member_expression()?;
    if member.static_property_name()?.as_str()? != "test" {
        return None;
    }
    let namespace = stable_symbol(member.object(), scope)?;
    Some(format!("{}.test", scope.symbol_name(namespace)))
}

impl UrlVisitor<'_, '_> {
    pub(in super::super) fn suite_use(
        &mut self,
        call: &oxc_ast::ast::CallExpression<'_>,
    ) -> Option<()> {
        let member = call.callee.get_inner_expression().as_member_expression()?;
        let object = member.object().get_inner_expression();
        let receiver = stable_symbol(object, self.scope);
        let namespaced = receiver.is_none() && self.project_bindings.matches(object, self.scope);
        let value = call.arguments.first()?.as_expression()?;
        let bindings = &mut self.test_bindings;
        // Let may_override_base withhold visits even when another spread or
        // conditional branch would otherwise claim this as a factory result.
        let native =
            namespaced || receiver.is_some_and(|id| self.project_bindings.direct.contains(&id));
        let factory_receiver = receiver.is_some_and(|id| bindings.factory_results.contains(&id));
        if !(factory_receiver
            || native
            || receiver.is_some_and(|id| {
                bindings.direct.contains(&id) || bindings.option_receivers.contains(&id)
            }))
        {
            return None;
        }
        let argument = bindings.computed.options(value, self.scope).or_else(|| {
            // A parameter or destructured binding may have no recorded initializer.
            stable_symbol(value, self.scope).map(|_| SuiteOptions::Unknown)
        })?;
        let static_options = !factory_receiver && bindings.has_static_options(value, self.scope);
        // Keep composite options until the linker resolves imported parts.
        if static_options
            && !matches!(
                argument,
                SuiteOptions::Base(_) | SuiteOptions::Combined { .. } | SuiteOptions::Fallback(..)
            )
            && !(bindings.plain_options(value, self.scope)
                && matches!(argument, SuiteOptions::Unknown | SuiteOptions::UnknownBase))
        {
            return None;
        }
        let bare_import = stable_symbol(value, self.scope)
            .is_some_and(|id| self.scope.symbol_flags(id).is_import());
        bindings.uses.push(SuiteUse {
            registration: false,
            at_file_scope: false,
            fixture_callback: false,
            hook: None,
            parent_registration: None,
            test_name: None,
            callback_scope: crate::test_calls::TestOccurrenceScope::File,
            static_options,
            receiver: receiver_name(object, self.scope)?,
            native,
            factory_receiver,
            argument,
            conditional: self.status == crate::test_calls::TestStatus::Conditional,
            bare_import,
            withheld: static_options || native && may_override_base(call, bindings, self.scope),
            suite_path: self.suite_path.clone(),
            affected_statuses: Vec::new(),
            line: no_mistakes_ts_analysis::text::byte_offset_to_line(
                self.source,
                call.span.start as usize,
            ),
        });
        Some(())
    }
}
