include!("extract_recursion_types.rs");
include!("extract_recursion_guards.rs");
include!("extract_recursion_args.rs");
include!("extract_recursion_cursor.rs");
include!("extract_recursion_owner.rs");

fn collect_recursion_facts(program: &Program<'_>) -> RecursionFacts {
    let mut collector = RecursionCollector::default();
    collector.visit_program(program);
    collector.facts
}

#[derive(Clone)]
struct OwnerFrame {
    id: CallableId,
    span: (u32, u32),
    params: FxHashMap<String, usize>,
    param_defaults: Vec<Option<RecursiveArgProof>>,
    reassigned: FxHashSet<String>,
    const_proofs: FxHashMap<String, RecursiveArgProof>,
}

#[derive(Default)]
struct RecursionCollector {
    facts: RecursionFacts,
    owner: Option<OwnerFrame>,
    callback_params: FxHashSet<String>,
    guards: Vec<ParamGuard>,
    exclusive: Option<ExclusiveBranch>,
}

impl<'a> Visit<'a> for RecursionCollector {
    fn visit_function(&mut self, func: &Function<'a>, _: oxc_syntax::scope::ScopeFlags) {
        if let Some(body) = &func.body {
            self.enter_owner(CallableId(func.span.start), body.span, &func.params, &body.statements, true);
        }
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        if self.owner.is_none() {
            if let Some(body) = crate::ast::arrow_function_body(&arrow.body) {
                self.enter_owner(
                    CallableId(arrow.span.start),
                    body.span,
                    &arrow.params,
                    &body.statements,
                    true,
                );
                return;
            }
            let param_map = Self::param_map(&arrow.params);
            let param_defaults = Self::param_defaults(&arrow.params);
            let saved_owner = self.owner.replace(OwnerFrame {
                id: CallableId(arrow.span.start),
                span: (arrow.body.span().start, arrow.body.span().end),
                params: param_map,
                param_defaults,
                reassigned: fx_set(),
                const_proofs: fx_map(),
            });
            let saved_guards = std::mem::take(&mut self.guards);
            let saved_exclusive = self.exclusive.take();
            let saved_cb = std::mem::take(&mut self.callback_params);
            if let Some(expr) = arrow.body.as_expression() {
                self.visit_expression(expr);
            }
            self.owner = saved_owner;
            self.guards = saved_guards;
            self.exclusive = saved_exclusive;
            self.callback_params = saved_cb;
            return;
        }
        // Inline callback inside an owner keeps the enclosing owner so patterns like
        // `withTransaction((client) => fn(id, client))` can prove the guard on `fn`.
        let saved_cb = self.callback_params.clone();
        for param in &arrow.params.items {
            if let Some(name) = binding_identifier_name(&param.pattern) {
                self.callback_params.insert(name.to_string());
            }
        }
        walk::walk_arrow_function_expression(self, arrow);
        self.callback_params = saved_cb;
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.visit_statements_with_guards(&block.body);
    }

    fn visit_if_statement(&mut self, stmt: &oxc_ast::ast::IfStatement<'a>) {
        self.visit_expression(&stmt.test);
        let Some(owner) = self.owner.clone() else {
            walk::walk_if_statement(self, stmt);
            return;
        };
        let branch = stmt
            .alternate
            .as_ref()
            .map(|alt| ExclusiveBranch::IfElse {
                own_start: stmt.consequent.span().start,
                own_end: stmt.consequent.span().end,
                other_start: alt.span().start,
                other_end: alt.span().end,
            })
            .or_else(|| {
                stmt_always_exits(&stmt.consequent).then(|| {
                    let span = stmt.consequent.span();
                    self.facts
                        .early_return_spans
                        .entry(owner.id)
                        .or_default()
                        .push((span.start, span.end));
                    ExclusiveBranch::EarlyReturn {
                        branch_start: span.start,
                        branch_end: span.end,
                    }
                })
            });
        self.visit_if_arm(&owner, &stmt.test, false, branch, &stmt.consequent);
        if let Some(alt) = &stmt.alternate {
            let alt_branch = Some(ExclusiveBranch::IfElse {
                own_start: alt.span().start,
                own_end: alt.span().end,
                other_start: stmt.consequent.span().start,
                other_end: stmt.consequent.span().end,
            });
            self.visit_if_arm(&owner, &stmt.test, true, alt_branch, alt);
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(owner) = &self.owner {
            let has_spread_arg = call
                .arguments
                .iter()
                .any(|arg| matches!(arg, Argument::SpreadElement(_)));
            let arg_proofs = if self.guards.is_empty() {
                Vec::new()
            } else {
                let total = owner.param_defaults.len().max(call.arguments.len());
                (0..total)
                    .map(|index| {
                        let raw = if let Some(arg) = call.arguments.get(index) {
                            match arg.as_expression() {
                                Some(expr) => {
                                    eval_arg_proof(expr, &self.callback_params, &owner.const_proofs)
                                }
                                None => RecursiveArgProof::Opaque,
                            }
                        } else if has_spread_arg {
                            RecursiveArgProof::Opaque
                        } else {
                            RecursiveArgProof::Literal(LiteralVal::Undefined)
                        };
                        if matches!(raw, RecursiveArgProof::Literal(LiteralVal::Undefined)) {
                            if let Some(Some(default_proof)) = owner.param_defaults.get(index) {
                                return default_proof.clone();
                            }
                        }
                        raw
                    })
                    .collect()
            };
            self.facts.call_facts.insert(
                call.span.start,
                RecursiveCallFacts {
                    enclosing_owner: Some(owner.id),
                    owner_span: Some(owner.span),
                    guards: self.guards.clone(),
                    has_spread_arg,
                    arg_proofs,
                    exclusive_branch: self.exclusive.clone(),
                },
            );
        }
        walk::walk_call_expression(self, call);
    }
}
