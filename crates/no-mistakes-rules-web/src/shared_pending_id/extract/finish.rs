//! Hook return slot extraction, read-only helper check, and line conversion.

use super::super::facts::{
    ActionCall, ClearKind, FilePendingFacts, ReturnSlot, SlotKey, UnitFacts, ValueSource,
};
use super::expr;
use super::state::UnitScope;
use oxc_ast::ast::{Expression, ObjectPropertyKind, Statement};
use oxc_semantic::Scoping;

pub(super) fn collect_hook_returns(
    stmts: &[Statement<'_>],
    scope: &UnitScope,
    scoping: &Scoping,
    unit: &mut UnitFacts,
) {
    for stmt in stmts {
        let Statement::ReturnStatement(ret) = stmt else {
            continue;
        };
        let Some(arg) = &ret.argument else {
            continue;
        };
        match expr::unwrap_expr(arg) {
            Expression::ObjectExpression(obj) => {
                for prop in &obj.properties {
                    match prop {
                        ObjectPropertyKind::ObjectProperty(p) => {
                            let Some(key_val) = p.key.static_name() else {
                                unit.has_opaque_return = true;
                                continue;
                            };
                            let Some(key) = key_val.as_str() else {
                                unit.has_opaque_return = true;
                                continue;
                            };
                            if let Some(val) = expr::resolve_source(&p.value, scope, scoping) {
                                unit.returns.push(ReturnSlot {
                                    key: SlotKey::Named(key.to_owned()),
                                    value: val,
                                });
                            } else if let Some(sym) = expr::symbol_of(&p.value, scoping) {
                                if let Some(locks) = scope.global_lock_aliases.get(&sym) {
                                    if let Some(first) = locks.first() {
                                        unit.returns.push(ReturnSlot {
                                            key: SlotKey::Named(key.to_owned()),
                                            value: ValueSource::GlobalBusyOf(Box::new(
                                                first.clone(),
                                            )),
                                        });
                                    }
                                }
                            }
                        }
                        ObjectPropertyKind::SpreadProperty(_) => {
                            unit.has_opaque_return = true;
                        }
                        ObjectPropertyKind::MethodProperty(_) => {}
                    }
                }
            }
            Expression::ArrayExpression(arr) => {
                for (idx, elem) in arr.elements.iter().enumerate() {
                    if let Some(e) = elem.as_expression() {
                        if let Some(val) = expr::resolve_source(e, scope, scoping) {
                            unit.returns.push(ReturnSlot {
                                key: SlotKey::Index(idx),
                                value: val,
                            });
                        }
                    }
                }
            }
            other => {
                if let Some(val) = expr::resolve_source(other, scope, scoping) {
                    unit.returns.push(ReturnSlot {
                        key: SlotKey::Whole,
                        value: val,
                    });
                }
            }
        }
    }
}

pub(super) fn is_read_only_async_body(stmts: &[Statement<'_>]) -> bool {
    let mut saw_write = false;
    let mut saw_read = false;
    for stmt in stmts {
        if let Statement::ReturnStatement(ret) = stmt {
            if let Some(arg) = &ret.argument {
                if let Expression::AwaitExpression(a) = expr::unwrap_expr(arg) {
                    if let Expression::CallExpression(call) = expr::unwrap_expr(&a.argument) {
                        if super::handler::is_read_only_call(call) {
                            saw_read = true;
                        } else {
                            saw_write = true;
                        }
                    }
                }
            }
        }
    }
    saw_read && !saw_write
}

pub(super) fn finish_lines(source: &str, facts: &mut FilePendingFacts) {
    let newlines = memchr::memchr_iter(b'\n', source.as_bytes()).collect::<Vec<_>>();
    let line = |offset: usize| newlines.partition_point(|nl| *nl < offset) + 1;
    for unit in facts.units.values_mut() {
        for s in &mut unit.states {
            s.line = line(s.line);
        }
        for t in &mut unit.transitions {
            t.line = line(t.line);
        }
        for h in &mut unit.handlers {
            convert_handler_lines(h, &line);
        }
        for hc in &mut unit.hook_calls {
            hc.line = line(hc.line);
        }
        for g in &mut unit.guards {
            g.line = line(g.line);
            if let Some(ActionCall::Inline { handler }) = &mut g.action {
                convert_handler_lines(handler, &line);
            }
        }
        for cu in &mut unit.child_uses {
            cu.line = line(cu.line);
            for (_, val) in &mut cu.props {
                if let super::super::facts::PropVal::EqRow { line: pl, .. } = val {
                    *pl = line(*pl);
                }
            }
        }
        for esc in &mut unit.setter_escapes {
            esc.line = line(esc.line);
        }
    }
}

fn convert_handler_lines(h: &mut super::super::facts::HandlerFact, line: &impl Fn(usize) -> usize) {
    h.line = line(h.line);
    for set in &mut h.sets {
        set.line = line(set.line);
    }
    for (_, clear) in &mut h.clear_by_state {
        if let ClearKind::Unconditional { line: cl } = clear {
            *cl = line(*cl);
        }
    }
    for rg in &mut h.row_guards {
        rg.line = line(rg.line);
    }
}
