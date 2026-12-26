use crate::extract::extract_held_client_awaited_calls::{
    collect_awaited_calls, promise_combinator,
};
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{CallExpression, Expression, LogicalOperator, VariableDeclarator};

type Call = (u32, u32);

#[derive(Default)]
struct Saved {
    direct: FxHashSet<Call>,
    elements: FxHashSet<Call>,
}

#[derive(Default)]
pub(super) struct Returns<'a> {
    current: FxHashMap<&'a str, Saved>,
    scopes: Vec<FxHashMap<&'a str, Saved>>,
    sites: FxHashMap<Call, Vec<u32>>,
}

impl<'a> Returns<'a> {
    pub(super) fn enter(&mut self) {
        self.scopes.push(std::mem::take(&mut self.current));
    }

    pub(super) fn leave(&mut self) {
        self.current = self.scopes.pop().unwrap_or_default();
    }

    pub(super) fn shadow(&mut self, name: &'a str) {
        if name == "Promise" || self.lookup(name).is_some() {
            self.current.insert(name, Saved::default());
        }
    }

    fn lookup(&self, name: &str) -> Option<&Saved> {
        self.current
            .get(name)
            .or_else(|| self.scopes.iter().rev().find_map(|scope| scope.get(name)))
    }

    pub(super) fn sites(&self, call: Call) -> impl Iterator<Item = &u32> + Clone {
        self.sites.get(&call).into_iter().flatten()
    }

    pub(super) fn save(
        &mut self,
        item: &VariableDeclarator<'a>,
        global: bool,
        produced: &mut FxHashSet<Call>,
    ) {
        let Some(init) = &item.init else { return };
        let global = global && self.lookup("Promise").is_none();
        let mut saved = Saved::default();
        collect_awaited_calls(init, global, &mut saved.direct);
        produced.extend(&saved.direct);
        if let Some(id) = item.id.get_binding_identifier() {
            self.adopt(init, global, false, &mut saved.direct);
            self.adopt(init, global, true, &mut saved.elements);
            if !saved.direct.is_empty() || !saved.elements.is_empty() {
                self.current.insert(id.name.as_str(), saved);
            }
        }
    }

    pub(super) fn record(
        &mut self,
        value: &Expression<'a>,
        global: bool,
        at: u32,
        produced: &mut FxHashSet<Call>,
    ) {
        let global = global && self.lookup("Promise").is_none();
        let mut calls = FxHashSet::default();
        // A call written in the `return` is a producer too, not only a saved one.
        collect_awaited_calls(value, global, &mut calls);
        produced.extend(&calls);
        self.adopt(value, global, false, &mut calls);
        for call in calls {
            self.sites.entry(call).or_default().push(at);
        }
    }

    // An array is not itself a promise. Only a combinator consumes its elements.
    fn adopt(
        &mut self,
        expr: &Expression<'a>,
        global: bool,
        elements: bool,
        out: &mut FxHashSet<Call>,
    ) {
        match expr.get_inner_expression() {
            Expression::Identifier(id) => {
                if let Some(saved) = self.lookup(id.name.as_str()) {
                    out.extend(if elements {
                        &saved.elements
                    } else {
                        &saved.direct
                    });
                }
            }
            Expression::ArrayExpression(array) if elements => {
                for item in &array.elements {
                    if let oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) = item {
                        self.adopt(&spread.argument, global, true, out);
                    } else if let Some(expr) = item.as_expression() {
                        self.adopt(expr, global, false, out);
                    }
                }
            }
            Expression::CallExpression(call) if !elements => self.call(call, global, out),
            Expression::ConditionalExpression(cond) => {
                self.adopt(&cond.consequent, global, elements, out);
                self.adopt(&cond.alternate, global, elements, out);
            }
            Expression::LogicalExpression(logic) => {
                if logic.operator != LogicalOperator::And {
                    self.adopt(&logic.left, global, elements, out);
                }
                self.adopt(&logic.right, global, elements, out);
            }
            _ => {}
        }
    }

    fn handler(&mut self, expr: &Expression<'a>, global: bool, out: &mut FxHashSet<Call>) {
        let (params, body, result) = match expr.get_inner_expression() {
            Expression::ArrowFunctionExpression(arrow) => (
                &arrow.params,
                arrow.get_function_body(),
                arrow.get_expression(),
            ),
            Expression::FunctionExpression(function) if !function.generator => {
                (&function.params, function.body.as_deref(), None)
            }
            _ => return,
        };
        let returned = result.or_else(|| match body?.statements.as_slice() {
            [oxc_ast::ast::Statement::ReturnStatement(ret)] => ret.argument.as_ref(),
            _ => None,
        });
        if let Some(value) = returned {
            self.enter();
            for item in &params.items {
                for id in item.pattern.get_binding_identifiers() {
                    self.shadow(id.name.as_str());
                }
            }
            if let Some(r) = &params.rest {
                for id in r.rest.argument.get_binding_identifiers() {
                    self.shadow(id.name.as_str());
                }
            }
            self.adopt(
                value,
                global && self.lookup("Promise").is_none(),
                false,
                out,
            );
            self.leave();
        }
    }

    fn call(&mut self, call: &CallExpression<'a>, global: bool, out: &mut FxHashSet<Call>) {
        let mut args = call.arguments.iter().filter_map(|arg| arg.as_expression());
        if promise_combinator(call) {
            if let Some(input) = args.next().filter(|_| global) {
                self.adopt(input, global, true, out);
            }
            return;
        }
        if let Some(member) = call.callee.as_member_expression() {
            let method = member.static_property_name().and_then(|name| name.as_str());
            if matches!(method, Some("then" | "catch" | "finally")) {
                self.adopt(member.object(), global, false, out);
                for handler in args.take(if method == Some("then") { 2 } else { 1 }) {
                    self.handler(handler, global, out);
                }
                return;
            }
            if matches!(member.object().get_inner_expression(), Expression::Identifier(id) if id.name == "Promise")
            {
                if let Some(arg) = args.next().filter(|_| global && method == Some("resolve")) {
                    self.adopt(arg, global, false, out);
                }
                return;
            }
        }
        // Unknown forwarding helpers may adopt any directly supplied promise.
        for arg in args {
            self.adopt(arg, global, false, out);
        }
    }
}

#[cfg(test)]
#[path = "extract_held_client_returns_tests.rs"]
mod tests;
