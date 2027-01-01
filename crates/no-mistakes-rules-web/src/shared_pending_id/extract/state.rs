//! State, transition, hook-call, and local-alias binding collection.

mod hooks;
mod types;

use super::super::facts::{FilePendingFacts, HandlerFact, SlotKey, UnitFacts, ValueSource};
use super::expr::{is_global_lock_expr, resolve_source, unwrap_expr};
use super::module::ReactHooks;
pub(super) use hooks::collect_props;
use hooks::{
    is_custom_hook_call, register_hook_call, register_use_state, register_use_transition,
    try_prop_destructure,
};
use no_mistakes_core::fx::FxHashMap;
use oxc_ast::ast::{BindingPattern, Declaration, Expression, Statement, VariableDeclarator};
use oxc_semantic::{Scoping, SymbolId};

#[derive(Default)]
pub(super) struct UnitScope {
    aliases: FxHashMap<SymbolId, ValueSource>,
    pub(super) state_syms: FxHashMap<SymbolId, usize>,
    pub(super) setter_syms: FxHashMap<SymbolId, usize>,
    pub(super) transition_pending_syms: FxHashMap<SymbolId, usize>,
    pub(super) transition_start_syms: FxHashMap<SymbolId, usize>,
    pub(super) handler_syms: FxHashMap<SymbolId, usize>,
    pub(super) prop_syms: FxHashMap<SymbolId, String>,
    pub(super) prop_slot_syms: FxHashMap<SymbolId, (String, SlotKey)>,
    pub(super) hook_slot_syms: FxHashMap<SymbolId, (usize, SlotKey)>,
    pub(super) whole_hook_syms: FxHashMap<SymbolId, usize>,
    pub(super) global_lock_aliases: FxHashMap<SymbolId, Vec<ValueSource>>,
}

impl UnitScope {
    pub(super) fn lookup_value(&self, sym: SymbolId) -> Option<ValueSource> {
        if let Some(source) = self.aliases.get(&sym) {
            return Some(source.clone());
        }
        if let Some(&id) = self.state_syms.get(&sym) {
            return Some(ValueSource::LocalState(id));
        }
        if let Some(&id) = self.transition_pending_syms.get(&sym) {
            return Some(ValueSource::TransitionPending(id));
        }
        if let Some(&id) = self.handler_syms.get(&sym) {
            return Some(ValueSource::LocalHandler(id));
        }
        if let Some((call_id, slot)) = self.hook_slot_syms.get(&sym) {
            return Some(ValueSource::HookSlot {
                call_id: *call_id,
                slot: slot.clone(),
            });
        }
        if let Some(&call_id) = self.whole_hook_syms.get(&sym) {
            return Some(ValueSource::WholeHook(call_id));
        }
        if let Some((prop, slot)) = self.prop_slot_syms.get(&sym) {
            return Some(ValueSource::PropSlot {
                prop: prop.clone(),
                slot: slot.clone(),
            });
        }
        self.prop_syms.get(&sym).cloned().map(ValueSource::Prop)
    }

    pub(super) fn lookup_whole_hook(&self, sym: SymbolId) -> Option<usize> {
        self.whole_hook_syms.get(&sym).copied()
    }
}

pub(super) fn collect_unit_bindings(
    stmts: &[Statement<'_>],
    react: &ReactHooks,
    scoping: &Scoping,
    file_facts: &FilePendingFacts,
    unit: &mut UnitFacts,
    scope: &mut UnitScope,
) {
    for stmt in stmts {
        match stmt {
            Statement::VariableDeclaration(var) => {
                for decl in &var.declarations {
                    read_declarator(decl, react, scoping, file_facts, unit, scope);
                }
            }
            Statement::FunctionDeclaration(func) => {
                if let Some(id) = &func.id {
                    let hid = unit.handlers.len();
                    scope.handler_syms.insert(id.symbol_id(), hid);
                    unit.handlers.push(HandlerFact::empty(func.span.start));
                }
            }
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::VariableDeclaration(var) => {
                    for decl in &var.declarations {
                        read_declarator(decl, react, scoping, file_facts, unit, scope);
                    }
                }
                Declaration::FunctionDeclaration(func) => {
                    if let Some(id) = &func.id {
                        let hid = unit.handlers.len();
                        scope.handler_syms.insert(id.symbol_id(), hid);
                        unit.handlers.push(HandlerFact::empty(func.span.start));
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}

fn read_declarator(
    decl: &VariableDeclarator<'_>,
    react: &ReactHooks,
    scoping: &Scoping,
    file_facts: &FilePendingFacts,
    unit: &mut UnitFacts,
    scope: &mut UnitScope,
) {
    let Some(init) = decl.init.as_ref().map(unwrap_expr) else {
        return;
    };
    if let Expression::CallExpression(call) = init {
        if react.is_hook_call(&call.callee, scoping, "useState") {
            register_use_state(decl, call, unit, scope);
            return;
        }
        if react.is_hook_call(&call.callee, scoping, "useTransition") {
            register_use_transition(decl, unit, scope);
            return;
        }
        if react.is_hook_call(&call.callee, scoping, "useCallback") {
            if let (BindingPattern::BindingIdentifier(id), Some(cb)) = (
                &decl.id,
                call.arguments.first().and_then(|a| a.as_expression()),
            ) {
                register_handler_expr(id.symbol_id(), unwrap_expr(cb), unit, scope);
            }
            return;
        }
        if is_custom_hook_call(&call.callee, file_facts, scoping) {
            register_hook_call(decl, call, file_facts, scoping, unit, scope);
            return;
        }
    }
    if try_prop_destructure(decl, init, scoping, scope) {
        return;
    }
    let BindingPattern::BindingIdentifier(id) = &decl.id else {
        return;
    };
    if !register_handler_expr(id.symbol_id(), init, unit, scope) {
        let sym = id.symbol_id();
        if scoping.symbol_is_mutated(sym) || !scoping.symbol_redeclarations(sym).is_empty() {
            return;
        }
        if let Some(
            source @ (ValueSource::LocalState(_)
            | ValueSource::HookSlot { .. }
            | ValueSource::Prop(_)
            | ValueSource::PropSlot { .. }),
        ) = resolve_source(init, scope, scoping)
        {
            scope.aliases.insert(sym, source);
        }
        let mut locks = Vec::new();
        if is_global_lock_expr(init, scope, scoping, &mut locks) {
            scope.global_lock_aliases.insert(id.symbol_id(), locks);
        }
    }
}

fn register_handler_expr(
    sym: SymbolId,
    init: &Expression<'_>,
    unit: &mut UnitFacts,
    scope: &mut UnitScope,
) -> bool {
    let start = match init {
        Expression::ArrowFunctionExpression(a) => a.span.start,
        Expression::FunctionExpression(f) => f.span.start,
        _ => return false,
    };
    scope.handler_syms.insert(sym, unit.handlers.len());
    unit.handlers.push(HandlerFact::empty(start));
    true
}
