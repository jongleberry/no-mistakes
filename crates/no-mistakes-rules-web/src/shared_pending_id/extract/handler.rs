//! Handler body analysis: sets, clears, awaited writes, guards, and escapes.

mod calls;
mod guards;
mod visit;

pub(super) use calls::{is_collection_usage, is_read_only_call};

use super::super::facts::{
    ClearKind, FilePendingFacts, HandlerFact, HandlerRowGuard, RowKey, SetterEscape, StateSet,
    Target, UnitFacts,
};
use super::expr::{
    extract_row_key, is_block_conditional_clear, is_bool_literal, is_clear_literal,
    is_conditional_clear, symbol_of,
};
use super::state::UnitScope;
use no_mistakes_core::fx::FxHashMap;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, FormalParameter, Statement};
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, SymbolId};

pub(super) fn analyze_handler(
    params: &[FormalParameter<'_>],
    stmts: &[Statement<'_>],
    line: usize,
    scope: &UnitScope,
    scoping: &Scoping,
    file_facts: &FilePendingFacts,
    unit: &mut UnitFacts,
) -> HandlerFact {
    let mut param_syms: FxHashMap<SymbolId, usize> = FxHashMap::default();
    for (idx, param) in params.iter().enumerate() {
        if let BindingPattern::BindingIdentifier(ident) = &param.pattern {
            param_syms.insert(ident.symbol_id(), idx);
        }
    }
    let mut walker = HandlerWalker {
        scope,
        scoping,
        file_facts,
        param_syms,
        unit,
        in_finally: false,
        expected_keys: FxHashMap::default(),
        has_abort_or_seq: false,
        has_awaited_write: false,
        current_if_line: 0,
        sets: Vec::new(),
        clears: FxHashMap::default(),
        global_guard_states: Vec::new(),
        global_guard_transitions: Vec::new(),
        row_guards: Vec::new(),
        wrapped_transition: None,
        awaited_helpers: Vec::new(),
    };
    for stmt in stmts {
        walker.visit_statement(stmt);
    }
    HandlerFact {
        line,
        sets: walker.sets,
        clear_by_state: walker.clears.into_iter().collect(),
        has_awaited_write: walker.has_awaited_write,
        is_latest_only_read: walker.has_abort_or_seq,
        global_guard_states: walker.global_guard_states,
        global_guard_transitions: walker.global_guard_transitions,
        row_guards: walker.row_guards,
        wrapped_transition: walker.wrapped_transition,
        awaited_helpers: walker.awaited_helpers,
    }
}

pub(super) struct HandlerWalker<'a> {
    pub(super) scope: &'a UnitScope,
    pub(super) scoping: &'a Scoping,
    pub(super) file_facts: &'a FilePendingFacts,
    pub(super) param_syms: FxHashMap<SymbolId, usize>,
    pub(super) unit: &'a mut UnitFacts,
    pub(super) in_finally: bool,
    pub(super) expected_keys: FxHashMap<usize, Vec<(SymbolId, Vec<String>)>>,
    pub(super) has_abort_or_seq: bool,
    pub(super) has_awaited_write: bool,
    pub(super) current_if_line: usize,
    pub(super) sets: Vec<StateSet>,
    pub(super) clears: FxHashMap<usize, ClearKind>,
    pub(super) global_guard_states: Vec<usize>,
    pub(super) global_guard_transitions: Vec<usize>,
    pub(super) row_guards: Vec<HandlerRowGuard>,
    pub(super) wrapped_transition: Option<usize>,
    pub(super) awaited_helpers: Vec<Target>,
}

impl HandlerWalker<'_> {
    pub(super) fn param_path_of(&self, expr: &Expression<'_>) -> Option<(usize, Vec<String>)> {
        let RowKey::Path(root, props) = extract_row_key(expr, self.scoping)? else {
            return None;
        };
        let sym_idx: usize = root.strip_prefix("sym:")?.parse().ok()?;
        let (_, &param_idx) = self
            .param_syms
            .iter()
            .find(|(sym, _)| sym.index() == sym_idx)?;
        Some((param_idx, props))
    }

    pub(super) fn record_setter_call(&mut self, state_id: usize, call: &CallExpression<'_>) {
        let Some(arg) = call.arguments.first().and_then(|a| a.as_expression()) else {
            return;
        };
        let is_clear = is_clear_literal(arg);
        let is_bool = is_bool_literal(arg);
        if !is_bool {
            if let Some(st) = self.unit.states.get_mut(state_id) {
                st.has_non_bool_write = true;
            }
        }
        let expected = self
            .expected_keys
            .get(&state_id)
            .cloned()
            .unwrap_or_default();
        if is_conditional_clear(arg, &expected, self.scoping)
            || is_block_conditional_clear(arg, &expected, self.scoping)
        {
            self.clears.insert(state_id, ClearKind::ConditionalOnOwnId);
            return;
        }
        if is_clear || calls::is_updater_returning_clear(arg) {
            if self.in_finally || self.has_awaited_write {
                self.clears
                    .entry(state_id)
                    .or_insert(ClearKind::Unconditional {
                        line: call.span.start as usize,
                    });
            }
            if is_clear {
                self.sets.push(StateSet {
                    state_id,
                    line: call.span.start as usize,
                    param_path: None,
                    row_key: None,
                    is_clear: true,
                    is_bool: false,
                });
            }
            return;
        }
        if !is_bool {
            if let Some(sp) = calls::sym_path_of(arg, self.scoping) {
                self.expected_keys.entry(state_id).or_default().push(sp);
            }
            self.sets.push(StateSet {
                state_id,
                line: call.span.start as usize,
                param_path: self.param_path_of(arg),
                row_key: extract_row_key(arg, self.scoping),
                is_clear: false,
                is_bool: false,
            });
        }
    }

    pub(super) fn record_setter_escapes(&mut self, call: &CallExpression<'_>) {
        for arg in &call.arguments {
            if let Some(expr) = arg.as_expression() {
                if let Some(sym) = symbol_of(expr, self.scoping) {
                    if let Some(&state_id) = self.scope.setter_syms.get(&sym) {
                        self.unit.setter_escapes.push(SetterEscape {
                            state_id,
                            line: call.span.start as usize,
                        });
                    }
                }
            }
        }
    }
}
