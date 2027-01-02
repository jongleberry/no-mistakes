include!("extract_recursion_counter.rs");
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

struct OwnerFrame {
    id: CallableId,
    span: (u32, u32),
    params: FxHashMap<String, usize>,
    reassigned: FxHashSet<String>,
}

#[derive(Default)]
struct RecursionCollector {
    facts: RecursionFacts,
    owner: Option<OwnerFrame>,
    guards: Vec<Option<ParamGuard>>,
    exits: usize,
}

impl<'a> Visit<'a> for RecursionCollector {
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        // Use the same initializer and span as callable binding registration.
        let bound = binding_identifier_name(&decl.id).is_some()
            && matches!(
                decl.init.as_ref().map(callable_initializer),
                Some(Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_))
            );
        if bound {
            let owner = self.owner.take();
            walk::walk_variable_declarator(self, decl);
            self.owner = owner;
        } else {
            walk::walk_variable_declarator(self, decl);
        }
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        if self.owner.is_some()
            && func.r#type == oxc_ast::ast::FunctionType::FunctionExpression
            && func.id.is_none()
        {
            let exits = self.exits;
            self.guards.push(None);
            walk::walk_function(self, func, flags);
            self.guards.pop();
            self.exits = exits;
            return;
        }
        if let Some(body) = &func.body {
            self.enter_owner(
                CallableId(func.span.start),
                body.span,
                &func.params,
                func.generator,
                &body.statements,
            );
        }
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        if self.owner.is_none() {
            if let Some(body) = crate::ast::arrow_function_body(&arrow.body) {
                self.enter_owner(
                    CallableId(arrow.span.start),
                    body.span,
                    &arrow.params,
                    false,
                    &body.statements,
                );
                return;
            }
            let param_map = Self::param_map(&arrow.params);
            let saved_owner = self.owner.replace(OwnerFrame {
                id: CallableId(arrow.span.start),
                span: (arrow.params.span.start, arrow.body.span().end),
                reassigned: collect_reassigned(&arrow.params, &[], &param_map),
                params: param_map,
            });
            let saved_guards = std::mem::take(&mut self.guards);
            self.visit_formal_parameters(&arrow.params);
            if let Some(expr) = arrow.body.as_expression() {
                self.visit_expression(expr);
            }
            self.owner = saved_owner;
            self.guards = saved_guards;
            return;
        }
        self.guards.push(None);
        let exits = self.exits;
        walk::walk_arrow_function_expression(self, arrow);
        self.exits = exits;
        self.guards.pop();
    }

    fn enter_node(&mut self, kind: oxc_ast::AstKind<'a>) {
        if conditional_context(kind) {
            self.guards.push(None);
        }
    }

    fn leave_node(&mut self, kind: oxc_ast::AstKind<'a>) {
        use oxc_ast::AstKind;
        if conditional_context(kind) {
            self.guards.pop();
        }
        if matches!(
            kind,
            AstKind::ReturnStatement(_) | AstKind::ThrowStatement(_)
        ) {
            self.exits += 1;
        }
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.visit_statements_with_guards(&block.body);
    }

    fn visit_if_statement(&mut self, stmt: &oxc_ast::ast::IfStatement<'a>) {
        self.visit_expression(&stmt.test);
        let guard = self
            .owner
            .as_ref()
            .and_then(|owner| plain_guard(&stmt.test, owner));
        self.guards.push(guard);
        self.visit_statement(&stmt.consequent);
        self.guards.pop();
        if let Some(alt) = &stmt.alternate {
            self.guards.push(None);
            self.visit_statement(alt);
            self.guards.pop();
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.facts.record_arguments(call);
        if let Some(owner) = &self.owner {
            self.facts.call_facts.insert(
                call.span.start,
                RecursiveCallFacts {
                    enclosing_owner: Some(owner.id),
                    owner_span: Some(owner.span),
                    retry: retry(&self.guards, call),
                },
            );
        }
        walk::walk_call_expression(self, call);
    }
}

// A call inside one of these constructs needs more than syntactic reachability.
// Plain if arms are handled separately to retain the literal retry proof.
fn conditional_context(kind: oxc_ast::AstKind<'_>) -> bool {
    use oxc_ast::AstKind;
    match kind {
        AstKind::AssignmentExpression(assign) => assign.operator.is_logical(),
        // Instance initializers wait for construction. Static fields run at definition.
        AstKind::PropertyDefinition(field) => !field.r#static,
        AstKind::AccessorProperty(field) => !field.r#static,
        AstKind::ConditionalExpression(_)
        | AstKind::LogicalExpression(_)
        | AstKind::ChainExpression(_)
        | AstKind::LabeledStatement(_)
        | AstKind::ForStatement(_)
        | AstKind::ForOfStatement(_)
        | AstKind::ForInStatement(_)
        | AstKind::WhileStatement(_)
        | AstKind::DoWhileStatement(_)
        | AstKind::SwitchStatement(_)
        | AstKind::TryStatement(_)
        | AstKind::FormalParameter(_)
        | AstKind::AssignmentPattern(_)
        | AstKind::AssignmentTargetWithDefault(_)
        | AstKind::AssignmentTargetPropertyIdentifier(_) => true,
        _ => false,
    }
}
