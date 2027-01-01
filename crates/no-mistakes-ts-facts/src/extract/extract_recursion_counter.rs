// Record only direct tail calls behind one top-level guard. An earlier exit,
// a different binding or a spread can change the entry value or skip the call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecursionCounter {
    pub index: usize,
    pub default: Option<i64>,
    bound: i64,
    step: i64,
    test: BinaryOperator,
    exit: bool,
}

impl RecursionCounter {
    pub fn classify(self, start: i64) -> Retry {
        let passes = |value| match self.test {
            BinaryOperator::StrictEquality => value == self.bound,
            BinaryOperator::LessThan => value < self.bound,
            BinaryOperator::GreaterThan => value > self.bound,
            BinaryOperator::LessEqualThan => value <= self.bound,
            BinaryOperator::GreaterEqualThan => value >= self.bound,
            _ => unreachable!(),
        } != self.exit;
        if !passes(start) {
            return Retry::Disabled;
        }
        let next = start + self.step;
        if !passes(next) {
            return Retry::Disabled;
        }
        if next.abs_diff(self.bound) < start.abs_diff(self.bound) {
            Retry::Enabled
        } else {
            Retry::Unknown
        }
    }
}

fn counter_integer(expr: &Expression<'_>) -> Option<i64> {
    let Expression::NumericLiteral(n) = crate::syntax_helpers::unwrap_ts_wrappers(expr) else {
        return None;
    };
    // Leave room for an exact addition in JS and Rust.
    (n.value.fract() == 0.0 && n.value < 4_503_599_627_370_496.0).then_some(n.value as i64)
}

fn tail_call<'a>(stmt: &'a Statement<'a>) -> Option<&'a CallExpression<'a>> {
    let expr = match stmt {
        Statement::ReturnStatement(ret) => ret.argument.as_ref()?,
        Statement::ExpressionStatement(stmt) => &stmt.expression,
        Statement::BlockStatement(block) if block.body.len() == 1 => {
            return tail_call(&block.body[0])
        }
        _ => return None,
    };
    let expr = match expr {
        Expression::AwaitExpression(aw) => &aw.argument,
        _ => expr,
    };
    match expr {
        Expression::CallExpression(call)
            if !call.optional && matches!(call.callee, Expression::Identifier(_)) =>
        {
            Some(call)
        }
        _ => None,
    }
}

fn recursion_counter(
    stmts: &[Statement<'_>],
    params: &FormalParameters<'_>,
    names: &FxHashMap<String, usize>,
    reassigned: &FxHashSet<String>,
) -> Option<(u32, RecursionCounter)> {
    let (prefix, guard, call, exit) = match stmts {
        [prefix @ .., Statement::IfStatement(guard)] => {
            (prefix, guard, tail_call(&guard.consequent)?, false)
        }
        [prefix @ .., Statement::IfStatement(guard), tail]
            if stmt_always_exits(&guard.consequent) =>
        {
            (prefix, guard, tail_call(tail)?, true)
        }
        _ => return None,
    };
    if guard.alternate.is_some()
        || !prefix.iter().all(|stmt| {
            matches!(
                stmt,
                Statement::VariableDeclaration(_) | Statement::ExpressionStatement(_)
            )
        })
    {
        return None;
    }
    let Expression::BinaryExpression(test) = &guard.test else {
        return None;
    };
    if !matches!(
        test.operator,
        BinaryOperator::StrictEquality
            | BinaryOperator::LessThan
            | BinaryOperator::GreaterThan
            | BinaryOperator::LessEqualThan
            | BinaryOperator::GreaterEqualThan
    ) {
        return None;
    }
    let Expression::Identifier(id) = &test.left else {
        return None;
    };
    let name = id.name.as_str();
    let index = *names.get(name)?;
    if reassigned.contains(name)
        || call
            .arguments
            .iter()
            .take(index + 1)
            .any(|arg| matches!(arg, Argument::SpreadElement(_)))
    {
        return None;
    }
    let Expression::BinaryExpression(update) = call.arguments.get(index)?.as_expression()? else {
        return None;
    };
    if !matches!(&update.left, Expression::Identifier(lhs) if lhs.name == id.name) {
        return None;
    }
    let amount = counter_integer(&update.right).filter(|n| *n > 0)?;
    let step = match update.operator {
        BinaryOperator::Addition => amount,
        BinaryOperator::Subtraction => -amount,
        _ => return None,
    };
    Some((
        call.span.start,
        RecursionCounter {
            index,
            default: params.items[index]
                .initializer
                .as_deref()
                .and_then(counter_integer),
            bound: counter_integer(&test.right)?,
            step,
            test: test.operator,
            exit,
        },
    ))
}

impl RecursionFacts {
    fn record_arguments(&mut self, call: &CallExpression<'_>) {
        // Adapters such as fn.call(receiver, depth) shift positions.
        if !matches!(call.callee, Expression::Identifier(_)) {
            return;
        }
        for (index, arg) in call.arguments.iter().enumerate() {
            let Some(expr) = arg.as_expression() else {
                return;
            };
            if let Some(value) = counter_integer(expr) {
                self.numbers.insert((call.span.start, index), value);
            }
        }
        self.arities.insert(call.span.start, call.arguments.len());
    }
}
