//! Statement-level control-flow and transaction rollback analyzer for JS/TS.
use super::expr::eval_expr;
use super::helpers::collect_imports;
pub(super) use super::state::{ExitStates, FlowState};
use super::{EmbeddedExplainRollback, EnclosingRollbackHelper, RollbackStatus};
use crate::embedded::EmbeddedSqlCall;
use crate::fx::FxHashMap;
use oxc_ast::ast::{BindingPattern, Program, Statement, VariableDeclarationKind};

#[derive(Clone)]
pub(super) enum ImportTarget {
    Named { specifier: String, export: String },
    Namespace { specifier: String },
}

#[derive(Clone)]
pub(super) struct ActiveHelper {
    pub(super) specifier: String,
    pub(super) export: String,
    pub(super) callback_argument: usize,
    pub(super) callback_param_exec: Option<u32>,
    pub(super) has_params: bool,
}

pub(super) struct RecordedCall {
    pub(super) in_transaction: bool,
    pub(super) exec: Option<u32>,
    pub(super) dynamic_prefix: Option<String>,
    pub(super) helper: Option<ActiveHelper>,
}

pub(super) struct Analyzer<'a> {
    pub(super) call_map: &'a FxHashMap<(u32, u32), &'a EmbeddedSqlCall>,
    pub(super) imports: FxHashMap<String, ImportTarget>,
    pub(super) scopes: Vec<FxHashMap<String, u32>>,
    pub(super) const_strings: FxHashMap<String, String>,
    pub(super) next_id: u32,
    pub(super) results: FxHashMap<(u32, u32), EmbeddedExplainRollback>,
    pub(super) active_helper: Option<ActiveHelper>,
    pub(super) recorded_in_fn: Vec<((u32, u32), RecordedCall)>,
}

impl<'a> Analyzer<'a> {
    pub(super) fn alloc_binding(&mut self, name: &str) -> u32 {
        self.next_id += 1;
        let id = self.next_id;
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_owned(), id);
        }
        id
    }

    pub(super) fn lookup_binding(&self, name: &str) -> Option<u32> {
        self.scopes.iter().rev().find_map(|s| s.get(name).copied())
    }

    pub(super) fn reassign_binding(&mut self, name: &str, state: &mut FlowState) {
        if let Some(old) = self.lookup_binding(name) {
            state.in_tx.remove(&old);
        }
        self.next_id += 1;
        let new_id = self.next_id;
        for scope in self.scopes.iter_mut().rev() {
            if let Some(slot) = scope.get_mut(name) {
                *slot = new_id;
                return;
            }
        }
    }

    pub(super) fn bind_pattern(&mut self, pattern: &BindingPattern<'_>) {
        no_mistakes_ts_facts::ast::for_each_binding_name(pattern, &mut |name| {
            self.alloc_binding(name);
        });
    }

    pub(super) fn analyze_body(&mut self, stmts: &[Statement<'a>], helper: Option<ActiveHelper>) {
        let prev_helper = self.active_helper.take();
        let prev_recorded = std::mem::take(&mut self.recorded_in_fn);
        self.active_helper = helper;
        let joined = self
            .eval_statements(stmts, FlowState::default())
            .merge_all_exits()
            .unwrap_or_default();
        self.finalize_recorded(joined);
        self.active_helper = prev_helper;
        self.recorded_in_fn = prev_recorded;
    }

    pub(super) fn finalize_recorded(&mut self, joined: FlowState) {
        for (span, rec) in std::mem::take(&mut self.recorded_in_fn) {
            let post_status = joined
                .writes
                .get(&span)
                .map_or(RollbackStatus::Pending, |(_, s)| *s);
            let enclosing_helpers = rec
                .helper
                .into_iter()
                .map(|h| EnclosingRollbackHelper {
                    specifier: h.specifier,
                    export: h.export,
                    callback_argument: h.callback_argument,
                    executor_matches_callback: !h.has_params
                        || (h.callback_param_exec.is_some() && rec.exec == h.callback_param_exec),
                    callback_status: post_status,
                })
                .collect();
            self.results.insert(
                span,
                EmbeddedExplainRollback {
                    call_span: span,
                    in_transaction: rec.in_transaction,
                    post_status,
                    enclosing_helpers,
                    dynamic_prefix: rec.dynamic_prefix,
                },
            );
        }
    }

    pub(super) fn eval_statements(
        &mut self,
        stmts: &[Statement<'a>],
        state: FlowState,
    ) -> ExitStates {
        let mut exits = ExitStates::normal_only(state);
        for stmt in stmts {
            let Some(current) = exits.normal.take() else {
                break;
            };
            let step = self.eval_statement(stmt, current);
            exits.normal = step.normal;
            exits.return_exit = FlowState::join(exits.return_exit, step.return_exit);
            exits.throw_exit = FlowState::join(exits.throw_exit, step.throw_exit);
            exits.break_exit = FlowState::join(exits.break_exit, step.break_exit);
            exits.continue_exit = FlowState::join(exits.continue_exit, step.continue_exit);
        }
        exits
    }

    pub(super) fn eval_var_decl(
        &mut self,
        decl: &oxc_ast::ast::VariableDeclaration<'a>,
        state: FlowState,
    ) -> ExitStates {
        let mut exits = ExitStates::normal_only(state);
        for d in &decl.declarations {
            if let Some(init) = &d.init {
                if decl.kind == VariableDeclarationKind::Const {
                    if let BindingPattern::BindingIdentifier(id) = &d.id {
                        if let Some(s) = super::sql::leading_const_string(init) {
                            self.const_strings.insert(id.name.to_string(), s);
                        }
                    }
                }
                if let Some(cur) = exits.normal.take() {
                    exits = exits.join(eval_expr(self, init, cur));
                }
            }
            self.bind_pattern(&d.id);
        }
        exits
    }

    pub(super) fn eval_function_decl(&mut self, func: &oxc_ast::ast::Function<'a>) {
        let Some(body) = &func.body else { return };
        self.scopes.push(FxHashMap::default());
        for param in &func.params.items {
            self.bind_pattern(&param.pattern);
        }
        self.analyze_body(&body.statements, None);
        self.scopes.pop();
    }
}

pub(super) fn analyze_program<'a>(
    program: &Program<'a>,
    call_map: &'a FxHashMap<(u32, u32), &'a EmbeddedSqlCall>,
) -> Vec<EmbeddedExplainRollback> {
    let (imports, top_scope, next_id) = collect_imports(program);
    let mut analyzer = Analyzer {
        call_map,
        imports,
        scopes: vec![top_scope],
        const_strings: FxHashMap::default(),
        next_id,
        results: FxHashMap::default(),
        active_helper: None,
        recorded_in_fn: Vec::new(),
    };
    analyzer.analyze_body(&program.body, None);
    let mut out: Vec<_> = analyzer.results.into_values().collect();
    out.sort_by_key(|item| item.call_span);
    out
}
