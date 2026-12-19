use super::callbacks::{array_parameter, param_symbols, row_parameter, seeded_accumulator_is_row};
use super::{chain_root, projection, unwrap_ts_wrappers, CallExpression, Expression, Scan};

impl Scan<'_> {
    // Only an unconditional statement in this callback can detach its array.
    // The right hand side still reads the old receiver.
    fn rebound(
        &self,
        body: &oxc_ast::ast::FunctionBody<'_>,
        symbol: oxc_semantic::SymbolId,
    ) -> Option<u32> {
        body.statements.iter().find_map(|statement| {
            let oxc_ast::ast::Statement::ExpressionStatement(stmt) = statement else {
                return None;
            };
            let Expression::AssignmentExpression(assign) = unwrap_ts_wrappers(&stmt.expression)
            else {
                return None;
            };
            let (id, 0) = super::target(&assign.left)? else {
                return None;
            };
            (assign.operator == oxc_ast::ast::AssignmentOperator::Assign
                && self.scoping.get_reference(id.reference_id()).symbol_id() == Some(symbol)
                && projection::copy_receiver(&assign.right))
            .then_some(assign.span.end)
        })
    }

    /// The module binding a callback method call iterates, when the receiver
    /// chain starts at a module-scope name. Copying and in-place array methods
    /// can carry the root's row objects into their result, so the chain is
    /// walked through any static member call.
    fn receiver_symbol(&self, call: &CallExpression<'_>) -> Option<oxc_semantic::SymbolId> {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        if self.links.independent(&member.object, self.scoping) {
            return None;
        }
        let root = chain_root(&member.object)?;
        let reference = self.scoping.get_reference(root.reference_id());
        let module = reference.symbol_id().is_some_and(|symbol| {
            self.scoping.symbol_scope_id(symbol) == self.scoping.root_scope_id()
        });
        reference.symbol_id().filter(|_| module)
    }

    pub(super) fn note_row_params(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return;
        };
        let method = member.property.name.as_str();
        let Some(receiver) = self.receiver_symbol(call) else {
            return;
        };
        for argument in &call.arguments {
            let (params, expression, body) = match argument.as_expression().map(unwrap_ts_wrappers)
            {
                Some(Expression::ArrowFunctionExpression(arrow)) => (
                    &arrow.params,
                    arrow.get_expression(),
                    arrow.get_function_body(),
                ),
                Some(Expression::FunctionExpression(function)) => {
                    (&function.params, None, function.body.as_deref())
                }
                _ => continue,
            };
            let symbols = param_symbols(params);
            let seeded = call.arguments.len() > 1;
            for (index, param) in params.items.iter().enumerate() {
                for id in param.pattern.get_binding_identifiers() {
                    let Some(symbol) = id.symbol_id.get() else {
                        continue;
                    };
                    if array_parameter(method, index) {
                        if projection::copy_receiver(&member.object) {
                            self.copied.insert(symbol, 0);
                        } else if let Some(end) = body.and_then(|body| self.rebound(body, symbol)) {
                            self.copied.insert(symbol, end);
                        }
                        self.array_params.insert(symbol, receiver);
                        continue;
                    }
                    let row = match method {
                        "reduce" | "reduceRight" if index == 0 && seeded => {
                            seeded_accumulator_is_row(
                                expression,
                                body,
                                self.scoping,
                                symbols.get(1).copied().flatten(),
                                &self.links,
                                receiver,
                            )
                        }
                        _ => row_parameter(method, index, seeded),
                    };
                    if row
                        && !(matches!(
                            unwrap_ts_wrappers(&member.object),
                            Expression::Identifier(_)
                        ) && self.links.scalar_param(receiver, &param.pattern, symbol))
                    {
                        self.row_params.insert(symbol, receiver);
                    }
                }
            }
        }
    }
}
