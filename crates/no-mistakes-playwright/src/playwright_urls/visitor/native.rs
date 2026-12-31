//! Recognizing a native goto does not prove that relative URLs use the project base.
use super::project_base::stable_symbol;
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, VariableDeclarator};
use oxc_semantic::{Scoping, SymbolId};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
enum Receiver {
    Page,
    Factory,
    Fixtures,
}

fn fixture(name: &str) -> Option<Receiver> {
    match name {
        "page" => Some(Receiver::Page),
        "context" | "browser" => Some(Receiver::Factory),
        _ => None,
    }
}

#[derive(Default)]
pub(super) struct NativePages(HashMap<SymbolId, Receiver>);

impl NativePages {
    pub(super) fn register(&mut self, pattern: &BindingPattern<'_>) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                if let Some(id) = id.symbol_id.get() {
                    self.0.insert(id, Receiver::Fixtures);
                }
            }
            BindingPattern::ObjectPattern(object) => {
                for prop in &object.properties {
                    let BindingPattern::BindingIdentifier(local) = &prop.value else {
                        continue;
                    };
                    let kind = static_property_key_name(&prop.key)
                        .as_deref()
                        .and_then(fixture);
                    if let (Some(id), Some(kind)) = (local.symbol_id.get(), kind) {
                        self.0.insert(id, kind);
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn remember(&mut self, node: &VariableDeclarator<'_>, scope: &Scoping) {
        if self.0.is_empty() {
            return;
        }
        if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&node.id, &node.init) {
            if let (Some(id), Some(kind)) = (id.symbol_id.get(), self.receiver(init, scope)) {
                self.0.insert(id, kind);
            }
        }
    }

    fn receiver(&self, expr: &Expression<'_>, scope: &Scoping) -> Option<Receiver> {
        use Receiver::{Factory, Fixtures, Page};
        match expr.get_inner_expression() {
            Expression::AwaitExpression(expr) => self.receiver(&expr.argument, scope),
            Expression::StaticMemberExpression(member)
                if self.receiver(&member.object, scope) == Some(Fixtures) =>
            {
                fixture(member.property.name.as_str())
            }
            Expression::CallExpression(call) => {
                let member = call.callee.get_inner_expression().as_member_expression()?;
                match (
                    self.receiver(member.object(), scope)?,
                    member.static_property_name()?.as_str()?,
                ) {
                    (Factory, "newPage") => Some(Page),
                    (Factory, "newContext") | (Page, "context") => Some(Factory),
                    _ => None,
                }
            }
            _ => self.0.get(&stable_symbol(expr, scope)?).copied(),
        }
    }

    pub(super) fn opens(&self, call: &CallExpression<'_>, scope: &Scoping) -> bool {
        call.callee
            .get_inner_expression()
            .as_member_expression()
            .is_some_and(|member| self.receiver(member.object(), scope) == Some(Receiver::Page))
    }
}
