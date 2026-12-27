use super::ClosureCall;
use no_mistakes_dynamodb_engine::python::scope_flow::as_comprehension;
use ruff_python_ast::Expr;
use ruff_text_size::Ranged;

// The visitor sees calls and walrus targets before their operands. A walrus
// can end at the same offset as its RHS. Execute both kinds of parent last.
pub(in super::super) fn children_first(calls: &mut [ClosureCall]) {
    for index in (0..calls.len()).rev() {
        let parent = &calls[index];
        let nested = calls[index + 1..]
            .iter()
            .take_while(|child| child.start >= parent.start && child.offset <= parent.offset)
            .count();
        calls[index..=index + nested].rotate_left(1);
    }
}

// Direct call arguments execute before the enclosing call. Stop at other
// expression forms because a short circuit can skip their effects.
pub(in super::super) fn eager_calls(expr: &Expr, ends: &mut Vec<u32>) {
    if let Some((generators, _, _)) = as_comprehension(expr) {
        if let Some(first) = generators.first() {
            eager_calls(&first.iter, ends);
        }
        return;
    }
    if let Expr::Named(named) = expr {
        eager_calls(&named.value, ends);
        ends.push(named.end().to_u32());
        return;
    }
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
