use super::super::computed::SuiteOptions;
use super::stable_symbol;
use oxc_ast::ast::CallExpression;

#[derive(Clone, PartialEq, Eq)]
pub struct SuiteUse {
    pub receiver: String,
    pub factory_receiver: bool,
    pub bare_import: bool,
    pub argument: SuiteOptions,
    pub suite_path: Vec<u32>,
    pub line: u32,
}

impl super::super::UrlVisitor<'_, '_> {
    pub(in super::super) fn imported_use(&mut self, call: &CallExpression<'_>) -> Option<()> {
        let member = call.callee.get_inner_expression().as_member_expression()?;
        let receiver = stable_symbol(member.object(), self.scope)?;
        let value = call.arguments.first()?.as_expression()?;
        let bindings = &mut self.test_bindings;
        let factory_receiver = bindings.factories.contains(&receiver);
        // Factory results are proven across files later, so keep direct
        // objects that imported receivers leave to extraction-time handling.
        if !factory_receiver
            && (!bindings.option_receivers.contains(&receiver)
                || bindings.has_static_options(value, self.scope))
        {
            return None;
        }
        let argument = bindings.computed.options(value, self.scope)?;
        let bare_import = stable_symbol(value, self.scope)
            .is_some_and(|id| self.scope.symbol_flags(id).is_import());
        bindings.uses.push(SuiteUse {
            receiver: self.scope.symbol_name(receiver).to_string(),
            factory_receiver,
            argument,
            bare_import,
            suite_path: self.suite_path.clone(),
            line: no_mistakes_ts_analysis::text::byte_offset_to_line(
                self.source,
                call.span.start as usize,
            ),
        });
        Some(())
    }
}
