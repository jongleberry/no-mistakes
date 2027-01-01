fn eval_arg_proof(expr: &Expression<'_>) -> RecursiveArgProof {
    let expr = crate::syntax_helpers::unwrap_ts_wrappers(expr);
    if let Some(lit) = literal_val(expr) {
        return RecursiveArgProof::Literal(lit);
    }
    match expr {
        Expression::ObjectExpression(obj) => {
            let mut props: Vec<(String, RecursiveArgProof)> = Vec::new();
            for prop in &obj.properties {
                match prop {
                    ObjectPropertyKind::SpreadProperty(_) => props.clear(),
                    ObjectPropertyKind::ObjectProperty(p) => {
                        if p.key.is_computed() {
                            props.clear();
                        } else if let Some(key) = p.key.static_name() {
                            if let Some(key) = key.as_str() {
                                props.retain(|(k, _)| k != key);
                                props.push((key.to_owned(), eval_arg_proof(&p.value)));
                            }
                        }
                    }
                    ObjectPropertyKind::MethodProperty(m) => {
                        if m.key.is_computed() {
                            props.clear();
                        } else if let Some(key) = m.key.static_name() {
                            if let Some(key) = key.as_str() {
                                props.retain(|(k, _)| k != key);
                                // A getter can return any value.
                            }
                        }
                    }
                }
            }
            RecursiveArgProof::ObjectWithProp(props)
        }
        Expression::ArrayExpression(_)
        | Expression::NewExpression(_)
        | Expression::ArrowFunctionExpression(_)
        | Expression::FunctionExpression(_) => RecursiveArgProof::TruthyNonNullish,
        _ => RecursiveArgProof::Opaque,
    }
}

fn stmt_always_exits(stmt: &Statement<'_>) -> bool {
    match stmt {
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
        Statement::BlockStatement(block) => block.body.last().is_some_and(stmt_always_exits),
        _ => false,
    }
}

fn collect_reassigned_in_stmts(
    stmts: &[Statement<'_>],
    params: &FxHashMap<String, usize>,
) -> FxHashSet<String> {
    struct Writer<'a> {
        params: &'a FxHashMap<String, usize>,
        out: FxHashSet<String>,
    }
    impl<'a> Visit<'a> for Writer<'_> {
        fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
            for (name, _, _) in extract_value_flow::write_targets::targets(&assign.left) {
                if self.params.contains_key(name.as_str()) {
                    self.out.insert(name);
                }
            }
            walk::walk_assignment_expression(self, assign);
        }
        fn visit_update_expression(&mut self, update: &oxc_ast::ast::UpdateExpression<'a>) {
            if let oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) =
                &update.argument
            {
                if self.params.contains_key(id.name.as_str()) {
                    self.out.insert(id.name.to_string());
                }
            }
            walk::walk_update_expression(self, update);
        }
        fn visit_binding_identifier(&mut self, id: &oxc_ast::ast::BindingIdentifier<'a>) {
            if self.params.contains_key(id.name.as_str()) {
                self.out.insert(id.name.to_string());
            }
        }
    }
    let mut writer = Writer {
        params,
        out: fx_set(),
    };
    for stmt in stmts {
        writer.visit_statement(stmt);
    }
    writer.out
}

fn literal_val(expr: &Expression<'_>) -> Option<LiteralVal> {
    match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::BooleanLiteral(lit) => Some(LiteralVal::Bool(lit.value)),
        Expression::NumericLiteral(lit) if lit.value.is_finite() => {
            Some(LiteralVal::num(lit.value))
        }
        Expression::StringLiteral(lit) => lit.value.as_str().map(|s| LiteralVal::Str(s.to_owned())),
        Expression::NullLiteral(_) => Some(LiteralVal::Null),
        Expression::Identifier(id) if id.name == "undefined" => Some(LiteralVal::Undefined),
        Expression::UnaryExpression(u)
            if u.operator == oxc_ast::ast::UnaryOperator::UnaryNegation =>
        {
            if let Expression::NumericLiteral(lit) =
                crate::syntax_helpers::unwrap_ts_wrappers(&u.argument)
            {
                lit.value.is_finite().then(|| LiteralVal::num(-lit.value))
            } else {
                None
            }
        }
        _ => None,
    }
}
