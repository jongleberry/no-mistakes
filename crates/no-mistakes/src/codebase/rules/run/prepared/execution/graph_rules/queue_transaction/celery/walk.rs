use super::bindings::{self as b, Scope};
use super::calls::FindingKind;
use super::scope::TxState;
use no_mistakes_dynamodb_engine::python::scope_flow::Flow;
use no_mistakes_dynamodb_engine::python::scope_flow::{
    apply_walrus, hide_params, hide_target, record_if_active, LoopExits,
};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::Targets;
use ruff_python_ast::{Expr, ModModule, Stmt};

pub(super) type Violation = (usize, &'static str, FindingKind);

pub(super) fn violations(
    mod_ast: &ModModule,
    source: &str,
    targets: &Targets<'_>,
) -> Vec<Violation> {
    let mut w = Walker {
        source,
        targets,
        module_scope: Scope::new(),
        collect_only: true,
        in_function: false,
        loop_exits: None,
        try_states: None,
        out: Vec::new(),
    };
    let mut mod_scope = Scope::new();
    w.stmts(&mod_ast.body, &mut mod_scope, TxState::None);
    w.module_scope = mod_scope;
    w.collect_only = false;
    w.stmts(&mod_ast.body, &mut Scope::new(), TxState::None);
    w.out.sort();
    w.out.dedup();
    w.out
}

pub(super) struct Walker<'a, 'b> {
    pub(super) source: &'a str,
    pub(super) targets: &'a Targets<'b>,
    pub(super) module_scope: Scope,
    pub(super) collect_only: bool,
    pub(super) in_function: bool,
    pub(super) loop_exits: Option<LoopExits<b::Binding>>,
    pub(super) try_states: Option<Scope>,
    pub(super) out: Vec<Violation>,
}

impl Walker<'_, '_> {
    pub(super) fn stmts(&mut self, body: &[Stmt], scope: &mut Scope, in_tx: TxState) -> bool {
        for stmt in body {
            if !self.stmt(stmt, scope, in_tx) {
                return false;
            }
        }
        true
    }

    pub(super) fn eval_expr(&mut self, expr: &Expr, scope: &mut Scope, in_tx: TxState, cond: bool) {
        if in_tx.is_active() && !self.collect_only {
            return super::calls::inspect_calls(
                self.source,
                self.targets,
                expr,
                scope,
                in_tx,
                &mut self.out,
                cond,
            );
        }
        apply_walrus(expr, scope, cond, b::resolve_expr);
    }

    fn stmt(&mut self, stmt: &Stmt, scope: &mut Scope, in_tx: TxState) -> bool {
        match stmt {
            Stmt::Import(node) => b::apply_import(node, scope, self.targets),
            Stmt::ImportFrom(node) => b::apply_import_from(node, scope, self.targets),
            Stmt::Assign(_) | Stmt::AnnAssign(_) | Stmt::AugAssign(_) | Stmt::Delete(_) => {
                self.visit_binding_stmt(stmt, scope, in_tx);
            }
            Stmt::TypeAlias(node) => {
                // Deliberately skip lazy PEP 695 `value` and `type_params`.
                hide_target(&node.name, scope);
            }
            Stmt::FunctionDef(node) => self.visit_function(node, scope, in_tx),
            Stmt::ClassDef(node) => self.visit_class(node, scope, in_tx),
            Stmt::With(node) => self.visit_with(node, scope, in_tx),
            Stmt::If(node) => return self.visit_if(node, scope, in_tx),
            Stmt::For(node) => return self.visit_for(node, scope, in_tx),
            Stmt::While(node) => return self.visit_while(node, scope, in_tx),
            Stmt::Try(node) => return self.visit_try(node, scope, in_tx),
            Stmt::Match(node) => return self.visit_match(node, scope, in_tx),
            Stmt::Expr(node) => self.eval_expr(&node.value, scope, in_tx, false),
            Stmt::Return(node) => {
                if let Some(val) = &node.value {
                    self.eval_expr(val, scope, in_tx, false);
                }
            }
            Stmt::Raise(node) => {
                for expr in [node.exc.as_deref(), node.cause.as_deref()]
                    .into_iter()
                    .flatten()
                {
                    self.eval_expr(expr, scope, in_tx, false);
                }
            }
            Stmt::Assert(node) => {
                self.eval_expr(&node.test, scope, in_tx, false);
                if let Some(msg) = &node.msg {
                    self.eval_expr(msg, scope, in_tx, true);
                }
            }
            Stmt::Break(_) => {
                if let Some(exits) = &mut self.loop_exits {
                    exits.record_break(scope);
                }
            }
            Stmt::Continue(_) => {
                if let Some(exits) = &mut self.loop_exits {
                    exits.record_continue(scope);
                }
            }
            // Deliberately skipped: no executable expressions or local rebindings.
            Stmt::Global(_) | Stmt::Nonlocal(_) | Stmt::Pass(_) | Stmt::IpyEscapeCommand(_) => {}
        }
        record_if_active(&mut self.try_states, scope);
        !matches!(
            stmt,
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Raise(_) | Stmt::Return(_)
        )
    }

    fn visit_function(
        &mut self,
        node: &ruff_python_ast::StmtFunctionDef,
        scope: &mut Scope,
        in_tx: TxState,
    ) {
        let task_binding = b::task_decorator_binding(&node.decorator_list, &node.name, scope);
        for dec in &node.decorator_list {
            self.eval_expr(&dec.expression, scope, in_tx, false);
        }
        for d in node
            .parameters
            .iter_non_variadic_params()
            .filter_map(|p| p.default.as_deref())
        {
            self.eval_expr(d, scope, in_tx, false);
        }
        if !self.collect_only && !in_tx.is_active() {
            let tx = node.decorator_list.iter().fold(TxState::None, |acc, d| {
                acc.enter(b::tx_boundary_state(&d.expression, scope, self.targets))
            });
            let mut inner = if self.in_function {
                scope.clone()
            } else {
                self.module_scope.clone()
            };
            hide_params(&node.parameters, &mut inner);
            let prev_fn = self.in_function;
            let (prev_loop, prev_try) = (self.loop_exits.take(), self.try_states.take());
            self.in_function = true;
            self.stmts(&node.body, &mut inner, tx);
            (self.loop_exits, self.try_states) = (prev_loop, prev_try);
            self.in_function = prev_fn;
        }
        scope.remove(node.name.as_str());
        if let Some(binding) = task_binding {
            scope.insert(node.name.to_string(), binding);
        }
    }

    fn visit_class(
        &mut self,
        node: &ruff_python_ast::StmtClassDef,
        scope: &mut Scope,
        in_tx: TxState,
    ) {
        for dec in &node.decorator_list {
            self.eval_expr(&dec.expression, scope, in_tx, false);
        }
        if let Some(args) = &node.arguments {
            for arg in &args.args {
                self.eval_expr(arg, scope, in_tx, false);
            }
            for kw in &args.keywords {
                self.eval_expr(&kw.value, scope, in_tx, false);
            }
        }
        if !self.collect_only {
            let mut inner = scope.clone();
            let (prev_loop, prev_try) = (self.loop_exits.take(), self.try_states.take());
            self.stmts(&node.body, &mut inner, in_tx);
            (self.loop_exits, self.try_states) = (prev_loop, prev_try);
        }
        scope.remove(node.name.as_str());
    }
}
