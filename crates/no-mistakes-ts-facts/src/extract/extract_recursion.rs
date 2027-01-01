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
}

impl<'a> Visit<'a> for RecursionCollector {
    fn visit_function(&mut self, func: &Function<'a>, _: oxc_syntax::scope::ScopeFlags) {
        if let Some(body) = &func.body {
            self.enter_owner(
                CallableId(func.span.start),
                body.span,
                &func.params,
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
                    &body.statements,
                );
                return;
            }
            let param_map = Self::param_map(&arrow.params);
            let saved_owner = self.owner.replace(OwnerFrame {
                id: CallableId(arrow.span.start),
                span: (arrow.body.span().start, arrow.body.span().end),
                params: param_map,
                reassigned: fx_set(),
            });
            let saved_guards = std::mem::take(&mut self.guards);
            if let Some(expr) = arrow.body.as_expression() {
                self.visit_expression(expr);
            }
            self.owner = saved_owner;
            self.guards = saved_guards;
            return;
        }
        self.guards.push(None);
        walk::walk_arrow_function_expression(self, arrow);
        self.guards.pop();
    }

    fn visit_conditional_expression(&mut self, expr: &oxc_ast::ast::ConditionalExpression<'a>) {
        self.guards.push(None);
        walk::walk_conditional_expression(self, expr);
        self.guards.pop();
    }

    fn visit_logical_expression(&mut self, expr: &oxc_ast::ast::LogicalExpression<'a>) {
        self.guards.push(None);
        walk::walk_logical_expression(self, expr);
        self.guards.pop();
    }

    fn visit_switch_statement(&mut self, stmt: &oxc_ast::ast::SwitchStatement<'a>) {
        // Case fallthrough makes the controlling predicate ambiguous.
        self.guards.push(None);
        walk::walk_switch_statement(self, stmt);
        self.guards.pop();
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
