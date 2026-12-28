use super::{stable_symbol, Computed, SuiteOptions};
use oxc_ast::ast::{BindingPattern, Expression, Statement};
use oxc_semantic::{Scoping, SymbolId};

impl Computed {
    pub(super) fn remember_base(&mut self, id: SymbolId, value: &Expression<'_>, scope: &Scoping) {
        if let Some(text) = self.base_string(value, scope) {
            self.strings.insert(id, text);
        }
    }

    fn base_string(&self, value: &Expression<'_>, scope: &Scoping) -> Option<String> {
        match value.get_inner_expression() {
            Expression::StringLiteral(text) => Some(text.value.as_str()?.to_owned()),
            expr => self.strings.get(&stable_symbol(expr, scope)?).cloned(),
        }
    }

    pub(super) fn base(&self, value: &Expression<'_>, scope: &Scoping) -> SuiteOptions {
        let value = supplied_value(value).unwrap_or(value);
        self.base_string(value, scope)
            .map_or(SuiteOptions::UnknownBase, SuiteOptions::Base)
    }
}

// A fixture supplies its value through its second parameter, not its return.
// Limit the proof to an unconditional, single awaited invocation.
fn supplied_value<'a>(value: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    let Expression::ArrowFunctionExpression(f) = value.get_inner_expression() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(param) = &f.params.items.get(1)?.pattern else {
        return None;
    };
    let [Statement::ExpressionStatement(stmt)] = f.get_function_body()?.statements.as_slice()
    else {
        return None;
    };
    let Expression::AwaitExpression(awaited) = stmt.expression.get_inner_expression() else {
        return None;
    };
    let Expression::CallExpression(call) = awaited.argument.get_inner_expression() else {
        return None;
    };
    let Expression::Identifier(id) = call.callee.get_inner_expression() else {
        return None;
    };
    if id.name != param.name || call.optional || call.arguments.len() != 1 {
        return None;
    }
    call.arguments[0].as_expression()
}
