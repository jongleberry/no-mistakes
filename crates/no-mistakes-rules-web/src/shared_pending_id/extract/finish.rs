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
            Expression::ObjectExpression(obj) => collect_object_return(obj, scope, scoping, unit),
            Expression::ArrayExpression(arr) => collect_array_return(arr, scope, scoping, unit),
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

fn collect_object_return(
    obj: &oxc_ast::ast::ObjectExpression<'_>,
    scope: &UnitScope,
    scoping: &Scoping,
    unit: &mut UnitFacts,
) {
    for prop in &obj.properties {
        match prop {
            ObjectPropertyKind::ObjectProperty(p) => {
                let Some(key) = p
                    .key
                    .static_name()
                    .and_then(|v| v.as_str().map(str::to_owned))
                else {
                    continue;
                };
                if let Some(value) = return_value_for(&p.value, scope, scoping) {
                    unit.returns.push(ReturnSlot {
                        key: SlotKey::Named(key),
                        value,
                    });
                }
            }
            ObjectPropertyKind::SpreadProperty(_) => {
                unit.returns.clear();
                return;
            }
            ObjectPropertyKind::MethodProperty(_) => {}
        }
    }
}

fn return_value_for(
    value_expr: &Expression<'_>,
    scope: &UnitScope,
    scoping: &Scoping,
) -> Option<ValueSource> {
    if let Some(val) = expr::resolve_source(value_expr, scope, scoping) {
        return Some(val);
    }
    let sym = expr::symbol_of(value_expr, scoping)?;
    let first = scope.global_lock_aliases.get(&sym)?.first()?;
    Some(ValueSource::GlobalBusyOf(Box::new(first.clone())))
}

fn collect_array_return(
    arr: &oxc_ast::ast::ArrayExpression<'_>,
    scope: &UnitScope,
    scoping: &Scoping,
    unit: &mut UnitFacts,
) {
    for (idx, elem) in arr.elements.iter().enumerate() {
        if let Some(value) = elem
            .as_expression()
            .and_then(|e| expr::resolve_source(e, scope, scoping))
        {
            unit.returns.push(ReturnSlot {
                key: SlotKey::Index(idx),
                value,
            });
        }
    }
}

pub(super) fn is_read_only_async_body(stmts: &[Statement<'_>], scoping: &Scoping) -> bool {
    let [Statement::ReturnStatement(ret)] = stmts else {
        return false;
    };
    let Some(Expression::AwaitExpression(a)) = ret.argument.as_ref().map(expr::unwrap_expr) else {
        return false;
    };
    let Expression::CallExpression(call) = expr::unwrap_expr(&a.argument) else {
        return false;
    };
    call.arguments.len() == 1 && super::handler::is_read_only_call(call, scoping)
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
                } else if let super::super::facts::PropVal::Action(ActionCall::Inline { handler }) =
                    val
                {
                    convert_handler_lines(handler, &line);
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
        if let ClearKind::Unconditional { line: cl, .. } = clear {
            *cl = line(*cl);
        }
    }
    for rg in &mut h.row_guards {
        rg.line = line(rg.line);
    }
}
