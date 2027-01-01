impl RecursionCollector {
    fn param_map(params: &FormalParameters<'_>) -> FxHashMap<String, usize> {
        let mut map = fx_map();
        for (index, param) in params.items.iter().enumerate() {
            if let Some(name) = binding_identifier_name(&param.pattern) {
                map.insert(name.to_string(), index);
            }
        }
        map
    }

    fn param_defaults(params: &FormalParameters<'_>) -> Vec<Option<RecursiveArgProof>> {
        let no_cb = fx_set();
        let no_consts = fx_map();
        params
            .items
            .iter()
            .map(|param| {
                let init = param.initializer.as_deref().or_else(|| match &param.pattern {
                    BindingPattern::AssignmentPattern(assign) => Some(&assign.right),
                    _ => None,
                })?;
                Some(eval_arg_proof(init, &no_cb, &no_consts))
            })
            .collect()
    }

    fn enter_owner(
        &mut self,
        id: CallableId,
        span: oxc_span::Span,
        params: &FormalParameters<'_>,
        stmts: &[Statement<'_>],
        check_cursor: bool,
    ) {
        let param_map = Self::param_map(params);
        let param_defaults = Self::param_defaults(params);
        let reassigned = collect_reassigned_in_stmts(stmts, &param_map);
        if check_cursor {
            detect_recursive_capped_cursor(
                stmts,
                &param_map,
                &reassigned,
                &mut self.facts.recursive_capped_cursor_calls,
            );
        }
        let saved_owner = self.owner.replace(OwnerFrame {
            id,
            span: (span.start, span.end),
            params: param_map,
            param_defaults,
            reassigned,
            const_proofs: fx_map(),
        });
        let saved_guards = std::mem::take(&mut self.guards);
        let saved_exclusive = self.exclusive.take();
        let saved_cb = std::mem::take(&mut self.callback_params);
        self.visit_statements_with_guards(stmts);
        self.owner = saved_owner;
        self.guards = saved_guards;
        self.exclusive = saved_exclusive;
        self.callback_params = saved_cb;
    }

    fn visit_statements_with_guards(&mut self, stmts: &[Statement<'_>]) {
        let saved_guard_len = self.guards.len();
        let saved_exclusive = self.exclusive.clone();
        for stmt in stmts {
            if let Statement::VariableDeclaration(decl) = stmt {
                if decl.kind == VariableDeclarationKind::Const {
                    for d in &decl.declarations {
                        if let (Some(name), Some(init)) = (binding_identifier_name(&d.id), &d.init) {
                            let proof = if let Some(owner) = &self.owner {
                                eval_arg_proof(init, &self.callback_params, &owner.const_proofs)
                            } else {
                                RecursiveArgProof::Opaque
                            };
                            if let Some(owner) = &mut self.owner {
                                if !matches!(proof, RecursiveArgProof::Opaque) {
                                    owner.const_proofs.insert(name.to_string(), proof);
                                }
                            }
                        }
                    }
                }
            }
            self.visit_statement(stmt);
            // If an `if (cond) { return/throw; }` always exits, the negated guard
            // holds for all subsequent statements in this block.
            if let Statement::IfStatement(if_stmt) = stmt {
                if if_stmt.alternate.is_none() && stmt_always_exits(&if_stmt.consequent) {
                    if let Some(owner) = &self.owner {
                        extract_guards_from_expr(
                            &if_stmt.test,
                            &owner.params,
                            &owner.reassigned,
                            true,
                            &mut self.guards,
                        );
                    }
                }
            }
        }
        self.guards.truncate(saved_guard_len);
        self.exclusive = saved_exclusive;
    }

    fn visit_if_arm(
        &mut self,
        owner: &OwnerFrame,
        test: &Expression<'_>,
        negated: bool,
        branch: Option<ExclusiveBranch>,
        arm: &Statement<'_>,
    ) {
        let saved_guards = self.guards.len();
        let saved_exclusive = self.exclusive.clone();
        extract_guards_from_expr(test, &owner.params, &owner.reassigned, negated, &mut self.guards);
        self.exclusive = branch;
        self.visit_statement(arm);
        self.guards.truncate(saved_guards);
        self.exclusive = saved_exclusive;
    }
}
