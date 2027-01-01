fn detect_recursive_capped_cursor(
    stmts: &[Statement<'_>],
    params: &FxHashMap<String, usize>,
    reassigned: &FxHashSet<String>,
    out: &mut FxHashMap<u32, u32>,
) {
    // No intervening writes or escapes of the awaited result.
    let [Statement::IfStatement(cap), Statement::VariableDeclaration(decl), Statement::IfStatement(done), Statement::ReturnStatement(ret)] =
        stmts
    else {
        return;
    };
    if done.alternate.is_some()
        || !matches!(&done.consequent, Statement::ReturnStatement(r) if r.argument.is_none())
    {
        return;
    }
    let Expression::UnaryExpression(test) = &done.test else {
        return;
    };
    if test.operator != oxc_ast::ast::UnaryOperator::LogicalNot {
        return;
    }
    let Expression::StaticMemberExpression(member) = &test.argument else {
        return;
    };
    if cap.alternate.is_some()
        || !matches!(&cap.consequent, Statement::ReturnStatement(r) if r.argument.is_none())
        || decl.kind != VariableDeclarationKind::Const
    {
        return;
    }
    let Some(counter) = cursor_exit_counter(&cap.test, params, reassigned) else {
        return;
    };
    let [d] = decl.declarations.as_slice() else {
        return;
    };
    let (Some(result), Some(Expression::AwaitExpression(aw))) =
        (binding_identifier_name(&d.id), &d.init)
    else {
        return;
    };
    let Expression::CallExpression(read) = crate::syntax_helpers::unwrap_ts_wrappers(&aw.argument)
    else {
        return;
    };
    if !cursor_result_member(&test.argument, result) {
        return;
    }
    let Some(Expression::CallExpression(call)) = ret.argument.as_ref() else {
        return;
    };
    if call
        .arguments
        .iter()
        .any(|a| matches!(a, Argument::SpreadElement(_)))
    {
        return;
    }
    let arg = |i: usize| call.arguments.get(i).and_then(Argument::as_expression);
    if !arg(counter.index).is_some_and(|a| steps_counter(a, &counter.name, counter.increasing)) {
        return;
    }
    if let Some((index, name)) = counter.limit {
        if !matches!(arg(index), Some(Expression::Identifier(id)) if id.name == name.as_str()) {
            return;
        }
    }
    for (cursor, &index) in params {
        if !reassigned.contains(cursor)
            && read
                .arguments
                .iter()
                .filter_map(Argument::as_expression)
                .any(|a| recursive_cursor_arg_reads(a, cursor))
            && matches!(arg(index), Some(Expression::StaticMemberExpression(m)) if m.property.name == member.property.name && matches!(&m.object, Expression::Identifier(id) if id.name.as_str() == result))
        {
            out.insert(call.span.start, read.span.start);
            break;
        }
    }
}

struct CursorCounter {
    index: usize,
    name: String,
    increasing: bool,
    limit: Option<(usize, String)>,
}

fn cursor_exit_counter(
    test: &Expression<'_>,
    params: &FxHashMap<String, usize>,
    reassigned: &FxHashSet<String>,
) -> Option<CursorCounter> {
    let Expression::BinaryExpression(bin) = crate::syntax_helpers::unwrap_ts_wrappers(test) else {
        return None;
    };
    let Expression::Identifier(lhs) = crate::syntax_helpers::unwrap_ts_wrappers(&bin.left) else {
        return None;
    };
    let name = lhs.name.as_str();
    if reassigned.contains(name) {
        return None;
    }
    let idx = *params.get(name)?;
    let limit = match crate::syntax_helpers::unwrap_ts_wrappers(&bin.right) {
        Expression::NumericLiteral(n) if n.value.is_finite() => None,
        Expression::Identifier(rhs) if !reassigned.contains(rhs.name.as_str()) => {
            Some((*params.get(rhs.name.as_str())?, rhs.name.to_string()))
        }
        _ => return None,
    };
    let increasing = match bin.operator {
        BinaryOperator::GreaterEqualThan | BinaryOperator::GreaterThan => true,
        BinaryOperator::LessEqualThan | BinaryOperator::LessThan => false,
        _ => return None,
    };

    Some(CursorCounter {
        index: idx,
        name: name.to_owned(),
        increasing,
        limit,
    })
}

fn recursive_cursor_arg_reads(expr: &Expression<'_>, cursor: &str) -> bool {
    match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::ArrayExpression(arr) => arr
            .elements
            .iter()
            .filter_map(|el| el.as_expression())
            .any(|el| recursive_cursor_arg_reads(el, cursor)),
        other => cursor_argument_reads(other, cursor),
    }
}

fn steps_counter(expr: &Expression<'_>, name: &str, increasing: bool) -> bool {
    let Expression::BinaryExpression(bin) = crate::syntax_helpers::unwrap_ts_wrappers(expr) else {
        return false;
    };
    let expected_op = if increasing {
        BinaryOperator::Addition
    } else {
        BinaryOperator::Subtraction
    };
    if bin.operator != expected_op {
        return false;
    }
    matches!(crate::syntax_helpers::unwrap_ts_wrappers(&bin.left), Expression::Identifier(id) if id.name == name)
        && matches!(crate::syntax_helpers::unwrap_ts_wrappers(&bin.right), Expression::NumericLiteral(n) if n.value > 0.0 && n.value.is_finite())
}
