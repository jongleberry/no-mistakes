impl RecursionCollector {
    fn visit_guarded_expr(&mut self, test: &Expression<'_>, negated: bool, arm: &Expression<'_>) {
        let saved = self.guards.len();
        if let Some(owner) = &self.owner {
            extract_guards_from_expr(
                test,
                &owner.params,
                &owner.reassigned,
                negated,
                &mut self.guards,
            );
        }
        self.visit_expression(arm);
        self.guards.truncate(saved);
    }
}

impl ParamGuard {
    fn unknown() -> Self {
        Self {
            param_index: 0,
            prop: None,
            kind: ParamGuardKind::Unknown,
        }
    }
}

// Only a top-level const with a single reference can stand in for its literal.
// Any mutation, escape or shadowing invalidates the substitution.
fn single_use_literals(stmts: &[Statement<'_>]) -> FxHashMap<u32, RecursiveArgProof> {
    #[derive(Default)]
    struct Uses {
        bindings: FxHashSet<String>,
        reads: FxHashMap<String, Option<u32>>,
    }
    impl<'a> Visit<'a> for Uses {
        fn visit_binding_identifier(&mut self, id: &oxc_ast::ast::BindingIdentifier<'a>) {
            if !self.bindings.insert(id.name.to_string()) {
                self.reads.insert(id.name.to_string(), None);
            }
        }
        fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
            self.reads
                .entry(id.name.to_string())
                .and_modify(|r| *r = None)
                .or_insert(Some(id.span.start));
        }
    }
    let mut uses = Uses::default();
    let mut candidates = fx_map();
    for stmt in stmts {
        uses.visit_statement(stmt);
        if let Statement::VariableDeclaration(decl) = stmt {
            if decl.kind == VariableDeclarationKind::Const {
                for d in &decl.declarations {
                    if let (Some(name), Some(init)) = (binding_identifier_name(&d.id), &d.init) {
                        candidates.insert(name.to_string(), init);
                    }
                }
            }
        }
    }
    candidates
        .into_iter()
        .filter_map(|(name, init)| {
            let offset = (*uses.reads.get(&name)?)?;
            (offset >= init.span().end).then(|| (offset, eval_arg_proof(init)))
        })
        .collect()
}
