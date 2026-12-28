use super::super::{computed::SuiteOptions, may_override_base, UrlVisitor};
use super::stable_symbol;

#[derive(Clone, PartialEq, Eq)]
pub struct SuiteUse {
    pub registration: bool,
    pub static_options: bool,
    pub receiver: String,
    pub bare_import: bool,
    pub withheld: bool,
    pub argument: SuiteOptions,
    pub conditional: bool,
    pub suite_path: Vec<u32>,
    pub line: u32,
}

impl SuiteUse {
    pub fn label(&self) -> String {
        if self.registration {
            format!("the fixture chain for {}", self.receiver)
        } else {
            format!("{}.use", self.receiver)
        }
    }
}

impl UrlVisitor<'_, '_> {
    pub(in super::super) fn suite_use(
        &mut self,
        call: &oxc_ast::ast::CallExpression<'_>,
    ) -> Option<()> {
        let member = call.callee.get_inner_expression().as_member_expression()?;
        let receiver = stable_symbol(member.object(), self.scope)?;
        let value = call.arguments.first()?.as_expression()?;
        let bindings = &mut self.test_bindings;
        let native = self.project_bindings.direct.contains(&receiver);
        if !(native
            || bindings.direct.contains(&receiver)
            || bindings.option_receivers.contains(&receiver))
        {
            return None;
        }
        let argument = bindings.computed.options(value, self.scope).or_else(|| {
            // A parameter or destructured binding may have no recorded initializer.
            stable_symbol(value, self.scope).map(|_| SuiteOptions::Unknown)
        })?;
        let static_options = bindings.has_static_options(value, self.scope);
        // A literal base cannot prove that a spread did not replace the page.
        if static_options
            && (!bindings.plain_options(value, self.scope)
                || !matches!(
                    argument,
                    SuiteOptions::Base(_) | SuiteOptions::Unknown | SuiteOptions::UnknownBase
                ))
        {
            return None;
        }
        let bare_import = stable_symbol(value, self.scope)
            .is_some_and(|id| self.scope.symbol_flags(id).is_import());
        bindings.uses.push(SuiteUse {
            registration: false,
            static_options,
            receiver: self.scope.symbol_name(receiver).to_string(),
            argument,
            conditional: self.status == crate::test_calls::TestStatus::Conditional,
            bare_import,
            withheld: static_options || native && may_override_base(call, bindings, self.scope),
            suite_path: self.suite_path.clone(),
            line: no_mistakes_ts_analysis::text::byte_offset_to_line(
                self.source,
                call.span.start as usize,
            ),
        });
        Some(())
    }
}
