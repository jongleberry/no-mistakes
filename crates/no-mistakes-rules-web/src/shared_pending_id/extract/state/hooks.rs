//! `useState`, `useTransition`, and custom hook call registration.

use super::super::super::facts::{
    FilePendingFacts, HookCall, SlotKey, StateFact, Target, TransitionFact, UnitFacts,
};
use super::super::expr::symbol_of;
use super::super::module::target_for_expr;
use super::types::{is_bool_init, is_collection_init};
use super::UnitScope;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, VariableDeclarator};
use oxc_semantic::Scoping;

pub(super) fn register_use_state(
    decl: &VariableDeclarator<'_>,
    call: &CallExpression<'_>,
    unit: &mut UnitFacts,
    scope: &mut UnitScope,
) {
    let BindingPattern::ArrayPattern(arr) = &decl.id else {
        return;
    };
    let (
        Some(Some(BindingPattern::BindingIdentifier(state_id))),
        Some(Some(BindingPattern::BindingIdentifier(setter_id))),
    ) = (
        arr.elements.first().map(|e| e.as_binding_pattern()),
        arr.elements.get(1).map(|e| e.as_binding_pattern()),
    )
    else {
        return;
    };
    let id = unit.states.len();
    scope.state_syms.insert(state_id.symbol_id(), id);
    scope.setter_syms.insert(setter_id.symbol_id(), id);
    unit.states.push(StateFact {
        id,
        line: decl.span.start as usize,
        is_collection: is_collection_init(call),
        is_bool_only: is_bool_init(call),
        used_as_collection: false,
        has_non_bool_write: false,
    });
}

pub(super) fn register_use_transition(
    decl: &VariableDeclarator<'_>,
    unit: &mut UnitFacts,
    scope: &mut UnitScope,
) {
    let BindingPattern::ArrayPattern(arr) = &decl.id else {
        return;
    };
    let id = unit.transitions.len();
    if let Some(BindingPattern::BindingIdentifier(p)) =
        arr.elements.first().and_then(|e| e.as_binding_pattern())
    {
        scope.transition_pending_syms.insert(p.symbol_id(), id);
    }
    if let Some(BindingPattern::BindingIdentifier(s)) =
        arr.elements.get(1).and_then(|e| e.as_binding_pattern())
    {
        scope.transition_start_syms.insert(s.symbol_id(), id);
    }
    unit.transitions.push(TransitionFact {
        line: decl.span.start as usize,
    });
}

pub(super) fn is_custom_hook_call(
    callee: &Expression<'_>,
    file_facts: &FilePendingFacts,
    scoping: &Scoping,
) -> bool {
    match target_for_expr(callee, file_facts, scoping) {
        Some(Target::Local(name)) => !is_js_builtin_callee(&name),
        Some(Target::Import(spec, _)) | Some(Target::Member(spec, _, _)) => spec != "react",
        None => false,
    }
}

fn is_js_builtin_callee(name: &str) -> bool {
    matches!(
        name,
        "Boolean"
            | "String"
            | "Number"
            | "Symbol"
            | "BigInt"
            | "Object"
            | "Array"
            | "JSON"
            | "Math"
            | "Date"
            | "Promise"
            | "RegExp"
            | "Error"
            | "parseInt"
            | "parseFloat"
            | "encodeURIComponent"
            | "decodeURIComponent"
            | "fetch"
    )
}

pub(super) fn register_hook_call(
    decl: &VariableDeclarator<'_>,
    call: &CallExpression<'_>,
    file_facts: &FilePendingFacts,
    scoping: &Scoping,
    unit: &mut UnitFacts,
    scope: &mut UnitScope,
) {
    let Some(target) = target_for_expr(&call.callee, file_facts, scoping) else {
        return;
    };
    let call_id = unit.hook_calls.len();
    unit.hook_calls.push(HookCall {
        target,
        line: call.span.start as usize,
    });
    match &decl.id {
        BindingPattern::BindingIdentifier(id) => {
            scope.whole_hook_syms.insert(id.symbol_id(), call_id);
        }
        BindingPattern::ObjectPattern(obj) => {
            for prop in &obj.properties {
                let Some(key_val) = prop.key.static_name() else {
                    continue;
                };
                let Some(key) = key_val.as_str() else {
                    continue;
                };
                if let BindingPattern::BindingIdentifier(id) = &prop.value {
                    scope
                        .hook_slot_syms
                        .insert(id.symbol_id(), (call_id, SlotKey::Named(key.to_owned())));
                }
            }
        }
        BindingPattern::ArrayPattern(arr) => {
            for (idx, elem) in arr.elements.iter().enumerate() {
                if let Some(BindingPattern::BindingIdentifier(id)) = elem.as_binding_pattern() {
                    scope
                        .hook_slot_syms
                        .insert(id.symbol_id(), (call_id, SlotKey::Index(idx)));
                }
            }
        }
        _ => {}
    }
}

pub(super) fn try_prop_destructure(
    decl: &VariableDeclarator<'_>,
    init: &Expression<'_>,
    scoping: &Scoping,
    scope: &mut UnitScope,
) -> bool {
    let BindingPattern::ObjectPattern(obj) = &decl.id else {
        return false;
    };
    let Some(sym) = symbol_of(init, scoping) else {
        return false;
    };
    let Some(prop_name) = scope.prop_syms.get(&sym).cloned() else {
        return false;
    };
    for prop in &obj.properties {
        let Some(key_val) = prop.key.static_name() else {
            continue;
        };
        let Some(key) = key_val.as_str() else {
            continue;
        };
        let id = match &prop.value {
            BindingPattern::BindingIdentifier(id) => Some(id),
            BindingPattern::AssignmentPattern(a) => match &a.left {
                BindingPattern::BindingIdentifier(id) => Some(id),
                _ => None,
            },
            _ => None,
        };
        if let Some(id) = id {
            scope.prop_slot_syms.insert(
                id.symbol_id(),
                (prop_name.clone(), SlotKey::Named(key.to_owned())),
            );
        }
    }
    true
}
