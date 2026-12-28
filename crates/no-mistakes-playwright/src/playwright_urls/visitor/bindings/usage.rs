use super::stable_symbol;
use oxc_ast::ast::{CallExpression, Expression};

#[derive(Clone, PartialEq, Eq)]
pub enum SuiteArgument {
    Imported(String),
    Called(String),
    Override,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SuiteUse {
    pub receiver: String,
    pub factory_receiver: bool,
    pub argument: SuiteArgument,
    pub suite_path: Vec<u32>,
    pub line: u32,
}

impl super::super::UrlVisitor<'_, '_> {
    pub(in super::super) fn imported_use(&mut self, call: &CallExpression<'_>) -> Option<()> {
        let member = call.callee.get_inner_expression().as_member_expression()?;
        let receiver = stable_symbol(member.object(), self.scope)?;
        let bindings = &mut self.test_bindings;
        let factory_receiver = bindings.factories.contains(&receiver);
        if !factory_receiver && !bindings.option_receivers.contains(&receiver) {
            return None;
        }
        let value = call
            .arguments
            .first()?
            .as_expression()?
            .get_inner_expression();
        let imported = |value: &Expression<'_>| {
            let id = stable_symbol(value, self.scope)?;
            bindings
                .option_receivers
                .contains(&id)
                .then(|| self.scope.symbol_name(id).to_string())
        };
        let argument = match value {
            Expression::CallExpression(factory) if factory_receiver => {
                SuiteArgument::Called(imported(&factory.callee)?)
            }
            _ if factory_receiver && bindings.has_options(value, self.scope) => {
                SuiteArgument::Override
            }
            _ => SuiteArgument::Imported(imported(value)?),
        };
        bindings.uses.push(SuiteUse {
            receiver: self.scope.symbol_name(receiver).to_string(),
            factory_receiver,
            argument,
            suite_path: self.suite_path.clone(),
            line: no_mistakes_ts_analysis::text::byte_offset_to_line(
                self.source,
                call.span.start as usize,
            ),
        });
        Some(())
    }
}
