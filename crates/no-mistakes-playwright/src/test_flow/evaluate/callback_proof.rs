use super::helpers::{self, MAX_DEPTH};
use super::proof_uses::uses_symbol;
use super::Modules;
use crate::test_flow::{Function, Param, Statement, Value};
use oxc_semantic::SymbolId;
use std::path::Path;

enum Use {
    Absent,
    Invalid,
    Once,
}

pub(in crate::test_flow::evaluate) fn proves_single_use<'a>(
    modules: &dyn Modules<'a>,
    file: &'a Path,
    function: &Function,
    param: SymbolId,
    depth: u8,
) -> bool {
    if depth >= MAX_DEPTH || !function.same_function_params.contains(&param) {
        return false;
    }
    let mut activations = 0;
    for statement in &function.body {
        match statement {
            Statement::Bind(_, _, value) if uses_symbol(value, param) => return false,
            Statement::Bind(_, _, _) | Statement::ReturnVoid => {}
            Statement::Call(_, value) | Statement::Return(_, value) => {
                match activation(modules, file, value, param, depth) {
                    Use::Absent => {}
                    Use::Once => activations += 1,
                    Use::Invalid => return false,
                }
            }
            Statement::Throw(_, _)
            | Statement::If { .. }
            | Statement::Loop { .. }
            | Statement::Switch { .. }
            | Statement::Try { .. } => return false,
        }
    }
    activations == 1
}

pub(in crate::test_flow::evaluate) fn param_is_only_returned(
    function: &Function,
    param: SymbolId,
) -> bool {
    if !function.same_function_params.contains(&param) {
        return false;
    }
    function.body.iter().all(|statement| match statement {
        Statement::Bind(_, _, value) | Statement::Call(_, value) => !uses_symbol(value, param),
        Statement::Return(_, value) => {
            !uses_symbol(value, param) || matches!(value, Value::Binding(id) if *id == param)
        }
        Statement::ReturnVoid => true,
        Statement::Throw(_, _)
        | Statement::If { .. }
        | Statement::Loop { .. }
        | Statement::Switch { .. }
        | Statement::Try { .. } => false,
    })
}

fn activation<'a>(
    modules: &dyn Modules<'a>,
    file: &'a Path,
    value: &Value,
    param: SymbolId,
    depth: u8,
) -> Use {
    if !uses_symbol(value, param) {
        return Use::Absent;
    }
    let Value::Call(callee, args, true) = value else {
        return Use::Invalid;
    };
    if args.iter().any(|arg| matches!(arg, Value::Spread(_))) {
        return Use::Invalid;
    }
    if matches!(callee.as_ref(), Value::Binding(id) if *id == param) {
        return if args.iter().any(|arg| uses_symbol(arg, param)) {
            Use::Invalid
        } else {
            Use::Once
        };
    }
    if uses_symbol(callee, param) {
        return Use::Invalid;
    }
    let positions = args
        .iter()
        .enumerate()
        .filter(|(_, arg)| matches!(arg, Value::Binding(id) if *id == param))
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    let [position] = positions.as_slice() else {
        return Use::Invalid;
    };
    if args
        .iter()
        .any(|arg| !matches!(arg, Value::Binding(id) if *id == param) && uses_symbol(arg, param))
    {
        return Use::Invalid;
    }
    let Some((target_file, target, target_param)) = forwarded(modules, file, callee, *position)
    else {
        return Use::Invalid;
    };
    if proves_single_use(modules, target_file, target, target_param, depth + 1) {
        Use::Once
    } else {
        Use::Invalid
    }
}

fn forwarded<'a>(
    modules: &dyn Modules<'a>,
    file: &'a Path,
    callee: &Value,
    position: usize,
) -> Option<(&'a Path, &'a Function, SymbolId)> {
    let (_, target) = helpers::resolve(modules, file, callee, |_| None);
    let (target_file, function) = target?.ok()?;
    let Some(Param::Name(symbol, _)) = function.params.get(position) else {
        return None;
    };
    Some((target_file, function, *symbol))
}
