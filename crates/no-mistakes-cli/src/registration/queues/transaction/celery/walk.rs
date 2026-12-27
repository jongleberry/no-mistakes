use super::bindings::{self as b, Scope};
use super::calls::FindingKind;
use super::scope::TxState;
use no_mistakes_dynamodb_engine::python::scope_flow::Flow;
use no_mistakes_dynamodb_engine::python::scope_flow::{
    apply_walrus, hide_target, Exceptions, LoopExits,
};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::Targets;
use ruff_python_ast::{Expr, ModModule, Stmt};
use ruff_text_size::Ranged;

// Direct call arguments execute before the enclosing call. Stop at other
// expression forms because a short circuit can skip their effects.
fn eager_calls(expr: &Expr, ends: &mut Vec<u32>) {
    if let Expr::Tuple(tuple) = expr {
        for item in &tuple.elts {
            eager_calls(item, ends);
        }
        return;
    }
    let Expr::Call(call) = expr else {
        return;
    };
    eager_calls(&call.func, ends);
    for arg in call
        .arguments
        .args
        .iter()
        .chain(call.arguments.keywords.iter().map(|k| &k.value))
    {
        eager_calls(arg, ends);
    }
    ends.push(call.end().to_u32());
}

pub(super) type Violation = (usize, &'static str, FindingKind);

pub(super) fn violations(
    mod_ast: &ModModule,
    source: &str,
    targets: &Targets<'_>,
    file: &str,
) -> Vec<Violation> {
    let mut w = Walker {
        source,
        file,
        targets,
        module_scope: Scope::new(),
        collect_only: true,
        in_function: false,
        loop_exits: None,
        try_states: Default::default(),
        effects: Default::default(),
    };
    let mut mod_scope = Scope::new();
    w.stmts(&mod_ast.body, &mut mod_scope, TxState::None);
    w.module_scope = mod_scope;
    w.collect_only = false;
    w.stmts(&mod_ast.body, &mut Scope::new(), TxState::None);
    w.effects.finish()
}

pub(super) struct Walker<'a, 'b> {
    pub(super) source: &'a str,
    pub(super) file: &'a str,
    pub(super) targets: &'a Targets<'b>,
    pub(super) module_scope: Scope,
    pub(super) collect_only: bool,
    pub(super) in_function: bool,
    pub(super) loop_exits: Option<LoopExits<b::Binding>>,
    pub(super) try_states: Exceptions<b::Binding>,
    pub(super) effects: super::helpers::Effects,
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
        if self.collect_only {
            return apply_walrus(expr, scope, cond, b::resolve_expr);
        }
        let mut discard = super::helpers::Calls::default();
        let track_captures = self.in_function && !self.effects.nested.is_empty();
        if let Some((state, out)) = self
            .effects
            .destination(in_tx)
            .or_else(|| track_captures.then_some((TxState::Definite, &mut discard)))
        {
            super::calls::inspect_calls(self.source, self.targets, expr, scope, state, out, cond);
            if !out.closures.is_empty() {
                let mut calls = std::mem::take(&mut out.closures);
                // The visitor sees the enclosing call first. Closing offsets
                // put inner calls before it and preserve sibling order.
                calls.sort_by_key(|call| call.offset);
                let mut eager = Vec::new();
                if !cond {
                    eager_calls(expr, &mut eager);
                }
                self.follow_nested(in_tx, calls, scope, &eager);
            }
            return;
        }
        apply_walrus(expr, scope, cond, b::resolve_expr);
    }

    fn stmt(&mut self, stmt: &Stmt, scope: &mut Scope, in_tx: TxState) -> bool {
        match stmt {
            Stmt::Import(node) => b::apply_import(node, scope, self.targets),
            Stmt::ImportFrom(node) => b::apply_import_from(node, scope, self.targets, self.file),
            Stmt::Assign(_) | Stmt::AnnAssign(_) | Stmt::AugAssign(_) | Stmt::Delete(_) => {
                self.visit_binding_stmt(stmt, scope, in_tx);
            }
            Stmt::TypeAlias(node) => {
                // Deliberately skip lazy PEP 695 `value` and `type_params`.
                hide_target(&node.name, scope);
            }
            Stmt::FunctionDef(node) => self.visit_function(node, scope, in_tx),
            Stmt::ClassDef(node) => self.visit_class(node, scope, in_tx),
            Stmt::With(node) => return self.visit_with(node, scope, in_tx),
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
            Stmt::Nonlocal(node) => {
                if let Some(id) = self.effects.current.filter(|_| !self.collect_only) {
                    self.effects
                        .nonlocals
                        .entry(id)
                        .or_default()
                        .extend(node.names.iter().map(ToString::to_string));
                }
            }
            Stmt::Break(_)
            | Stmt::Continue(_)
            | Stmt::Global(_)
            | Stmt::Pass(_)
            | Stmt::IpyEscapeCommand(_) => {}
        }
        self.try_states
            .finish_stmt(stmt, scope, self.loop_exits.as_mut())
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
            let (prev_loop, prev_try) =
                (self.loop_exits.take(), std::mem::take(&mut self.try_states));
            self.stmts(&node.body, &mut inner, in_tx);
            (self.loop_exits, self.try_states) = (prev_loop, prev_try);
        }
        scope.remove(node.name.as_str());
    }
}
