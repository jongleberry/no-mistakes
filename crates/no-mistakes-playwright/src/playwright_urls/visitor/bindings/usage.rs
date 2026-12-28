use super::super::{computed::SuiteOptions, may_override_base, UrlVisitor};
use super::stable_symbol;

#[derive(Clone, PartialEq, Eq)]
pub struct SuiteUse {
    pub receiver: String,
    pub bare_import: bool,
    pub withheld: bool,
    pub argument: SuiteOptions,
    pub suite_path: Vec<u32>,
    pub line: u32,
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
        // Let may_override_base withhold visits even when another spread or
        // conditional branch would otherwise claim this as a factory result.
        let native = self.project_bindings.direct.contains(&receiver);
        if !(native || bindings.option_receivers.contains(&receiver))
            || bindings.has_static_options(value, self.scope)
        {
            return None;
        }
        let argument = bindings.computed.options(value, self.scope).or_else(|| {
            // A parameter or destructured binding may have no recorded initializer.
            stable_symbol(value, self.scope).map(|_| SuiteOptions::Unknown)
        })?;
        let bare_import = stable_symbol(value, self.scope)
            .is_some_and(|id| self.scope.symbol_flags(id).is_import());
        bindings.uses.push(SuiteUse {
            receiver: self.scope.symbol_name(receiver).to_string(),
            argument,
            bare_import,
            withheld: native && may_override_base(call, bindings, self.scope),
            suite_path: self.suite_path.clone(),
            line: no_mistakes_ts_analysis::text::byte_offset_to_line(
                self.source,
                call.span.start as usize,
            ),
        });
        Some(())
    }
}
