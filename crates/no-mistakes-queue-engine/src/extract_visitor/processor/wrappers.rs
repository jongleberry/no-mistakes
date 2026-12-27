use super::{referenced_symbol, QueueVisitor};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{AssignmentTarget, CallExpression, Expression, Program};
use oxc_ast::ast::{BindingIdentifier, BindingPattern, Function, Statement};
use oxc_syntax::operator::AssignmentOperator;
use oxc_syntax::symbol::SymbolId;

#[derive(Default)]
pub(crate) struct ProcessorBindings<'a> {
    pub values: FxHashMap<SymbolId, &'a Expression<'a>>,
    parameters: FxHashMap<SymbolId, SymbolId>,
    replacements: FxHashMap<SymbolId, (u32, SymbolId)>,
    identities: FxHashSet<SymbolId>,
}

impl ProcessorBindings<'_> {
    pub(crate) fn note_wrapper(&mut self, func: &Function<'_>, id: &BindingIdentifier<'_>) {
        let (Some(symbol), Some(body), [param]) =
            (id.symbol_id.get(), &func.body, func.params.items.as_slice())
        else {
            return;
        };
        if func.r#async || func.generator || func.params.rest.is_some() {
            return;
        }
        let BindingPattern::BindingIdentifier(input) = &param.pattern else {
            return;
        };
        if let Some(id) = input.symbol_id.get() {
            self.parameters.insert(symbol, id);
        }
        // Only returning the sole input unchanged proves identity.
        let [Statement::ReturnStatement(ret)] = body.statements.as_slice() else {
            return;
        };
        if matches!(&ret.argument, Some(Expression::Identifier(value)) if value.name == input.name)
        {
            self.identities.insert(symbol);
        }
    }
}

impl QueueVisitor<'_> {
    // A single unconditional module-level assignment can replace a local
    // identity function with a wrapper that discards its argument.
    pub(crate) fn note_wrapper_replacements(&mut self, program: &Program<'_>) {
        let Some(scope) = self.scoping else { return };
        for stmt in &program.body {
            let Statement::ExpressionStatement(stmt) = stmt else {
                continue;
            };
            let Expression::AssignmentExpression(assign) = &stmt.expression else {
                continue;
            };
            let (AssignmentTarget::AssignmentTargetIdentifier(lhs), Expression::Identifier(rhs)) =
                (&assign.left, &assign.right)
            else {
                continue;
            };
            let (Some(target), Some(value)) =
                (referenced_symbol(self, lhs), referenced_symbol(self, rhs))
            else {
                continue;
            };
            if self.processor_consts.parameters.contains_key(&value)
                && assign.operator == AssignmentOperator::Assign
                && scope
                    .get_resolved_references(target)
                    .filter(|r| r.is_write())
                    .count()
                    == 1
            {
                self.processor_consts
                    .replacements
                    .insert(target, (assign.span.end, value));
            }
        }
    }

    pub(super) fn wrapped_callback(&self, expr: &Expression<'_>) -> bool {
        let Expression::CallExpression(call) = expr else {
            return false;
        };
        if self.discards_callback(call) {
            return false;
        }
        call.arguments
            .iter()
            .filter_map(|arg| arg.as_expression())
            .any(|arg| {
                let arg = arg.get_inner_expression();
                arg.is_function() || self.wrapped_callback(arg)
            })
    }

    fn discards_callback(&self, call: &CallExpression<'_>) -> bool {
        let (Expression::Identifier(id), [_], Some(scope)) =
            (&call.callee, call.arguments.as_slice(), self.scoping)
        else {
            return false;
        };
        let Some(mut symbol) = referenced_symbol(self, id) else {
            return false;
        };
        let bindings = &self.processor_consts;
        if let Some(&(end, replacement)) = bindings.replacements.get(&symbol) {
            if end < call.span.start && self.function_stack.is_empty() {
                symbol = replacement;
            }
        }
        if scope.symbol_is_mutated(symbol) || !scope.symbol_redeclarations(symbol).is_empty() {
            return false;
        }
        let param = match bindings.values.get(&symbol) {
            Some(Expression::ArrowFunctionExpression(arrow)) => {
                let [arg] = arrow.params.items.as_slice() else {
                    return false;
                };
                let BindingPattern::BindingIdentifier(id) = &arg.pattern else {
                    return false;
                };
                id.symbol_id.get()
            }
            // Ordinary functions can also reach the callback through arguments[0].
            _ if scope.root_unresolved_references().contains_key("arguments") => None,
            _ => bindings.parameters.get(&symbol).copied(),
        };
        param.is_some_and(|id| scope.get_resolved_references(id).next().is_none())
    }

    pub(super) fn identity_callback(&self, expr: &Expression<'_>) -> bool {
        let (Expression::CallExpression(call), Some(scope)) = (expr, self.scoping) else {
            return false;
        };
        let (Expression::Identifier(id), [callback]) = (&call.callee, call.arguments.as_slice())
        else {
            return false;
        };
        callback
            .as_expression()
            .is_some_and(|arg| arg.get_inner_expression().is_function())
            && referenced_symbol(self, id).is_some_and(|symbol| {
                self.processor_consts.identities.contains(&symbol)
                    && !scope.symbol_is_mutated(symbol)
                    && scope.symbol_redeclarations(symbol).is_empty()
            })
    }
}
