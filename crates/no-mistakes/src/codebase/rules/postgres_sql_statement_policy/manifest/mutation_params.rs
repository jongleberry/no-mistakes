use super::callbacks::{array_parameter, param_symbols, row_parameter, seeded_accumulator_is_row};
use super::{
    chain_root, projection, target_identifier, unwrap_ts_wrappers, Argument, CallExpression,
    Expression, Scan,
};

impl Scan<'_> {
    pub(super) fn assignment(&mut self, expr: &oxc_ast::ast::AssignmentExpression<'_>) {
        if !expr.operator.is_assign() && !expr.operator.is_logical() {
            return;
        }
        let Some((id, 0)) = super::target(&expr.left) else {
            return;
        };
        let Some(symbol) = self.scoping.get_reference(id.reference_id()).symbol_id() else {
            return;
        };
        self.links.assign(symbol, &expr.right, self.scoping);
        // Another copy cannot reattach a previously detached array parameter.
        if projection::copy_receiver(&expr.right) {
            if let Some(end) = self.copied.get_mut(&symbol) {
                if id.span.start >= *end {
                    *end = expr.span.end;
                }
            }
        }
    }

    pub(super) fn escape(&mut self, argument: &Argument<'_>) {
        let expr = match argument {
            Argument::SpreadElement(spread)
                if self.links.scalar_array(&spread.argument, self.scoping) =>
            {
                return
            }
            Argument::SpreadElement(spread) => &spread.argument,
            _ => argument.to_expression(),
        };
        if !self.links.scalar_read(expr, self.scoping) {
            self.note(target_identifier(expr, 0), true);
        }
    }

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
            let array = self.links.shape(&member.object, self.scoping);
            let element = array.element();
            let reducer = matches!(method, "reduce" | "reduceRight");
            if reducer {
                if let Some(Some(id)) = symbols.get(1) {
                    self.links.shapes.insert(*id, element.clone());
                }
            }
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
                        self.links.shapes.insert(symbol, array.clone());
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
                    if row {
                        let value = if reducer && index == 0 {
                            expression
                                .map(|e| self.links.shape(e, self.scoping))
                                .unwrap_or_default()
                        } else {
                            element.clone()
                        };
                        let binding = value.binding(&param.pattern, symbol);
                        if !binding.scalar() {
                            self.row_params.insert(symbol, receiver);
                            self.links.row(symbol, receiver);
                        }
                        self.links.shapes.insert(symbol, binding);
                    }
                }
            }
        }
    }
}
