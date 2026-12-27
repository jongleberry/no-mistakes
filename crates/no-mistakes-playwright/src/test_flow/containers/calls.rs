use super::reads::{read_root, ReadRoot};
use super::{CallExpression, Expression, References, SymbolId, LOCATORS};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;

const CALLBACK_COLLECTION_METHODS: &[&str] = &[
    "map",
    "flatMap",
    "forEach",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "some",
    "every",
    "reduce",
    "reduceRight",
    "sort",
    "toSorted",
];

pub(in crate::test_flow) fn is_collection_method(name: &str) -> bool {
    CALLBACK_COLLECTION_METHODS.contains(&name)
}

impl<'ast> References<'_, '_, 'ast> {
    pub(super) fn collect_call(&mut self, call: &CallExpression<'ast>) {
        if self.execution.deferred() {
            oxc_ast_visit::walk::walk_call_expression(self, call);
            return;
        }
        self.record_invocations(call);
        match read_root(call) {
            Some(ReadRoot::Field) => {}
            Some(ReadRoot::Name(id)) => match self.syntax.symbol(id) {
                Some(symbol) => self.facts.references.read_roots.push(symbol),
                None => self.facts.references.calls_other = true,
            },
            None => self.facts.references.calls_other = true,
        }
        let Some(receiver) = self.direct_locator_receiver(call) else {
            oxc_ast_visit::walk::walk_call_expression(self, call);
            return;
        };
        self.facts.references.bindings.push(receiver);
        self.facts.locator_receivers.push(receiver);
        if self.operation_depth != 0 {
            self.facts.operations.bindings.push(receiver);
        }
        if self.await_depth != 0 {
            self.facts.references.active_bindings.push(receiver);
            self.facts.operations.active_bindings.push(receiver);
        }
        self.operation_depth += 1;
        for argument in &call.arguments {
            self.visit_argument(argument);
        }
        self.operation_depth -= 1;
    }

    fn record_invocations(&mut self, call: &CallExpression<'ast>) {
        use crate::test_flow::syntax::{console_method, is_sync_builtin_call};
        if self.syntax.is_promise_all(call) {
            if super::implicit::has_thenable(self.syntax, call) {
                self.facts.operations.invokes_inline = true;
                self.facts.references.invokes_inline = true;
            }
            if let Some(input) = super::implicit::promise_input(self.syntax, call) {
                self.iterate(input);
            }
            return;
        }
        if super::stored::function_bind(call, self.syntax) {
            return;
        }
        self.invoke_target(&call.callee);
        // An unknown helper may invoke any callback supplied to it. Ordinary
        // conversions and logging only evaluate the argument expressions.
        if is_sync_builtin_call(call, self.syntax.semantic) {
            self.record_conversion(call);
        } else if console_method(call, self.syntax.semantic).is_none() {
            self.record_arguments(&call.arguments);
        } else {
            self.format_args(call, false);
        }
    }

    pub(super) fn record_arguments(&mut self, arguments: &[oxc_ast::ast::Argument<'ast>]) {
        for arg in arguments {
            if let oxc_ast::ast::Argument::SpreadElement(spread) = arg {
                self.record_target(&spread.argument);
            } else if let Some(value) = arg.as_expression() {
                self.record_target(value);
            }
        }
    }

    // Keep a mere value reference (e.g. Boolean(act)) distinct from a call.
    pub(super) fn record_target(&mut self, target: &Expression<'ast>) {
        self.selected_target(target, Vec::new());
    }

    pub(super) fn selected_target<'a>(
        &mut self,
        target: &'a Expression<'ast>,
        mut path: Vec<Option<&'a str>>,
    ) {
        let mut expr = target.get_inner_expression();
        loop {
            expr = match expr {
                Expression::StaticMemberExpression(member) => {
                    path.push(Some(member.property.name.as_str()));
                    member.object.get_inner_expression()
                }
                Expression::ComputedMemberExpression(member) => {
                    path.push(super::members::computed_key(member));
                    member.object.get_inner_expression()
                }
                Expression::ConditionalExpression(choice) => {
                    self.selected_target(&choice.consequent, path.clone());
                    choice.alternate.get_inner_expression()
                }
                Expression::LogicalExpression(choice) => {
                    self.selected_target(&choice.left, path.clone());
                    choice.right.get_inner_expression()
                }
                Expression::CallExpression(call) => {
                    let Some(receiver) = super::stored::bind_receiver(call) else {
                        return;
                    };
                    self.record_arguments(&call.arguments);
                    receiver.get_inner_expression()
                }
                Expression::SequenceExpression(sequence) => {
                    let Some(last) = sequence.expressions.last() else {
                        return;
                    };
                    last.get_inner_expression()
                }
                Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
                    self.inline_target(
                        expr.span().start,
                        crate::test_flow::syntax::param_use(expr, self.syntax.semantic),
                    );
                    return;
                }
                Expression::ObjectExpression(_)
                | Expression::ArrayExpression(_)
                | Expression::ClassExpression(_) => {
                    self.member_path(expr, &path, super::members::Access::Call);
                    return;
                }
                Expression::Identifier(id) => {
                    if let Some(symbol) = self
                        .syntax
                        .symbol(id)
                        .or_else(|| self.syntax.loop_head_symbol(id))
                    {
                        self.facts.references.invoked_bindings.push(symbol);
                        self.facts.operations.invoked_bindings.push(symbol);
                    }
                    return;
                }
                _ => return,
            };
        }
    }

    fn direct_locator_receiver(&self, call: &CallExpression<'ast>) -> Option<SymbolId> {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return None;
        };
        if call.optional || member.optional || !LOCATORS.contains(&member.property.name.as_str()) {
            return None;
        }
        let Expression::Identifier(receiver) = member.object.get_inner_expression() else {
            return None;
        };
        self.syntax.symbol(receiver)
    }
}

impl References<'_, '_, '_> {
    pub(super) fn record_binding(&mut self, symbol: SymbolId, read: bool) {
        let eager = !self.execution.deferred();
        if read {
            self.facts.references.bindings.push(symbol);
            if eager && self.operation_depth != 0 {
                self.facts.operations.bindings.push(symbol);
            }
        }
        if eager && self.await_depth != 0 {
            self.facts.references.active_bindings.push(symbol);
            self.facts.operations.active_bindings.push(symbol);
        }
    }
}
