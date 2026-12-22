//! Statement-level control-flow and transaction rollback analyzer for JS/TS.
use super::expr::eval_expr;
use super::helpers::collect_imports;
pub(super) use super::state::{ExitStates, FlowState};
use super::{EmbeddedExplainRollback, EnclosingRollbackHelper, RollbackStatus};
use crate::embedded::EmbeddedSqlCall;
use crate::fx::FxHashMap;
use oxc_ast::ast::{BindingPattern, Program, Statement};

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
    pub(super) imports: FxHashMap<u32, ImportTarget>,
    pub(super) scopes: Vec<FxHashMap<String, u32>>,
    pub(super) next_id: u32,
    pub(super) results: FxHashMap<(u32, u32), EmbeddedExplainRollback>,
    pub(super) active_helper: Option<ActiveHelper>,
    pub(super) recorded_in_fn: FxHashMap<(u32, u32), RecordedCall>,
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
            state.tx.remove(&old);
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

    pub(super) fn record_call(
        &mut self,
        span: (u32, u32),
        in_transaction: bool,
        exec: Option<u32>,
        dynamic_prefix: Option<String>,
    ) {
        self.recorded_in_fn
            .entry(span)
            .and_modify(|existing| existing.in_transaction &= in_transaction)
            .or_insert_with(|| RecordedCall {
                in_transaction,
                exec,
                dynamic_prefix,
                helper: self.active_helper.clone(),
            });
    }

    pub(super) fn analyze_body(&mut self, stmts: &[Statement<'a>], helper: Option<ActiveHelper>) {
        self.analyze_with_helper(helper, |a| a.eval_statements(stmts, FlowState::default()));
    }

    pub(super) fn analyze_with_helper(
        &mut self,
        helper: Option<ActiveHelper>,
        run: impl FnOnce(&mut Self) -> ExitStates,
    ) {
        let prev_helper = self.active_helper.take();
        let prev_recorded = std::mem::take(&mut self.recorded_in_fn);
        self.active_helper = helper;
        let joined = run(self).merge_all_exits().unwrap_or_default();
        self.finalize_recorded(joined);
        self.active_helper = prev_helper;
        self.recorded_in_fn = prev_recorded;
    }

    fn finalize_recorded(&mut self, joined: FlowState) {
        for (span, rec) in std::mem::take(&mut self.recorded_in_fn) {
            let post_status = joined
                .writes
                .get(&span)
                .map_or(RollbackStatus::Pending, |(_, status)| *status);
            let mut enclosing_helpers = Vec::new();
            if let Some(helper) = rec.helper {
                let executor_matches_callback = match (helper.callback_param_exec, rec.exec) {
                    (Some(param_id), Some(exec_id)) => param_id == exec_id,
                    (None, _) if !helper.has_params => true,
                    _ => false,
                };
                enclosing_helpers.push(EnclosingRollbackHelper {
                    specifier: helper.specifier,
                    export: helper.export,
                    callback_argument: helper.callback_argument,
                    executor_matches_callback,
                    callback_status: post_status,
                });
            }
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
            let Some(cur) = exits.normal.take() else {
                break;
            };
            exits = exits.join(self.eval_statement(stmt, cur));
        }
        exits
    }

    pub(super) fn eval_var_decl(
        &mut self,
        decl: &oxc_ast::ast::VariableDeclaration<'a>,
        state: FlowState,
    ) -> ExitStates {
        let mut exits = ExitStates::normal_only(state);
        for declarator in &decl.declarations {
            if let Some(init) = &declarator.init {
                if let Some(cur) = exits.normal.take() {
                    exits = exits.join(eval_expr(self, init, cur));
                }
            }
            self.bind_pattern(&declarator.id);
        }
        exits
    }
}

pub(super) fn analyze_program(
    program: &Program<'_>,
    call_map: &FxHashMap<(u32, u32), &EmbeddedSqlCall>,
) -> Vec<EmbeddedExplainRollback> {
    let (imports, top_scope, next_id) = collect_imports(program);
    let mut analyzer = Analyzer {
        call_map,
        imports,
        scopes: vec![top_scope],
        next_id,
        results: FxHashMap::default(),
        active_helper: None,
        recorded_in_fn: FxHashMap::default(),
    };
    analyzer.analyze_body(&program.body, None);
    let mut out: Vec<_> = analyzer.results.into_values().collect();
    out.sort_by_key(|item| item.call_span);
    out
}
