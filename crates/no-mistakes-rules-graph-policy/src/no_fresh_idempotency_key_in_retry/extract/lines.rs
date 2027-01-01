//! Byte-offset to 1-indexed line conversion for extracted facts.

use super::super::facts::{ArgFact, ExprFact, FileFacts, FnFacts};

pub(super) fn finish_lines(source: &str, facts: &mut FileFacts) {
    let newlines: Vec<usize> = source
        .bytes()
        .enumerate()
        .filter_map(|(idx, byte)| (byte == b'\n').then_some(idx))
        .collect();
    let line = |offset: usize| newlines.partition_point(|nl| *nl < offset) + 1;
    for func in &mut facts.functions {
        convert_fn(func, &line);
    }
}

fn convert_fn(func: &mut FnFacts, line: &impl Fn(usize) -> usize) {
    func.line = line(func.line);
    for binding in func.locals.values_mut() {
        if let super::super::facts::LocalBinding::Expr {
            expr,
            line: binding_line,
            ..
        } = binding
        {
            *binding_line = line(*binding_line);
            convert_expr(expr, line);
        }
    }
    for write in &mut func.outer_writes {
        write.line = line(write.line);
        convert_expr(&mut write.value, line);
    }
    for call in &mut func.calls {
        call.line = line(call.line);
        for arg in &mut call.args {
            convert_arg(arg, line);
        }
    }
    for write in &mut func.key_writes {
        write.line = line(write.line);
        convert_expr(&mut write.value, line);
        if let super::super::facts::KeyWriteKind::Spread(expr) = &mut write.kind {
            convert_expr(expr, line);
        }
    }
    for ret in &mut func.returns {
        convert_expr(ret, line);
    }
    for esc in &mut func.producer_escapes {
        esc.line = line(esc.line);
    }
}

fn convert_arg(arg: &mut ArgFact, line: &impl Fn(usize) -> usize) {
    match arg {
        ArgFact::Expr(expr) | ArgFact::Spread(expr) => convert_expr(expr, line),
        ArgFact::Object(props) => {
            for (_, value) in props {
                convert_arg(value, line);
            }
        }
        ArgFact::OpaqueObject
        | ArgFact::Callback(_)
        | ArgFact::ConditionalCallbacks(_)
        | ArgFact::Missing => {}
    }
}

fn convert_expr(expr: &mut ExprFact, line: &impl Fn(usize) -> usize) {
    match expr {
        ExprFact::Call {
            args,
            line: call_line,
            ..
        } => {
            *call_line = line(*call_line);
            for arg in args {
                convert_expr(arg, line);
            }
        }
        ExprFact::Derived(items) | ExprFact::Conditional(items) => {
            for item in items {
                convert_expr(item, line);
            }
        }
        ExprFact::NullishFallback { primary, fallback } => {
            convert_expr(primary, line);
            convert_expr(fallback, line);
        }
        ExprFact::Binding { .. }
        | ExprFact::TargetRef(_)
        | ExprFact::FnRef(_)
        | ExprFact::Unknown => {}
    }
}
