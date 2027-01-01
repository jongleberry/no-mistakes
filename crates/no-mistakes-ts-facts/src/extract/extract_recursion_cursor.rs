fn detect_recursive_capped_cursor(
    stmts: &[Statement<'_>],
    params: &FxHashMap<String, usize>,
    reassigned: &FxHashSet<String>,
    out: &mut FxHashMap<u32, u32>,
) {
    let mut counter_info = None;
    let mut page_reads: Vec<(String, u32, String)> = Vec::new();
    for stmt in stmts {
        if let Statement::IfStatement(if_stmt) = stmt {
            if matches!(if_stmt.consequent, Statement::ReturnStatement(ref ret) if ret.argument.is_none())
            {
                if let Some(info) = cursor_exit_counter(&if_stmt.test, params, reassigned) {
                    counter_info = Some((info, stmt.span().end));
                }
            }
        }
        if let Statement::VariableDeclaration(decl) = stmt {
            if decl.kind == VariableDeclarationKind::Const && decl.declarations.len() == 1 {
                let d = &decl.declarations[0];
                if let (Some(res_name), Some(Expression::AwaitExpression(aw))) =
                    (binding_identifier_name(&d.id), &d.init)
                {
                    if let Expression::CallExpression(call) =
                        crate::syntax_helpers::unwrap_ts_wrappers(&aw.argument)
                    {
                        for param_name in params.keys() {
                            if call
                                .arguments
                                .iter()
                                .filter_map(Argument::as_expression)
                                .any(|arg| recursive_cursor_arg_reads(arg, param_name))
                            {
                                page_reads.push((
                                    res_name.to_string(),
                                    call.span.start,
                                    param_name.clone(),
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    let (Some((counter, exit_end)), false) = (counter_info, page_reads.is_empty()) else {
        return;
    };
    // Only a direct tail call after the cap and read can inherit their bindings.
    let Some(Statement::ReturnStatement(ret)) = stmts.last() else {
        return;
    };
    let Some(Expression::CallExpression(call)) = ret.argument.as_ref() else {
        return;
    };
    if call.span.start < exit_end
        || call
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
    for (result, offset, cursor) in page_reads {
        if !reassigned.contains(&cursor)
            && arg(params[&cursor]).is_some_and(|a| cursor_result_member(a, &result))
        {
            out.insert(call.span.start, offset);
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
    let mut guards = Vec::new();
    extract_guards_from_expr(test, params, reassigned, false, &mut guards);
    for g in guards {
        let increasing = match g.kind {
            ParamGuardKind::Gte(_) | ParamGuardKind::Gt(_) if g.prop.is_none() => true,
            ParamGuardKind::Lte(_) | ParamGuardKind::Lt(_) if g.prop.is_none() => false,
            _ => continue,
        };
        if let Some((name, _)) = params.iter().find(|(_, &idx)| idx == g.param_index) {
            return Some(CursorCounter {
                index: g.param_index,
                name: name.clone(),
                increasing,
                limit: None,
            });
        }
    }

    let (idx, None) = param_ref(&bin.left, params, reassigned)? else {
        return None;
    };
    let Expression::Identifier(rhs) = crate::syntax_helpers::unwrap_ts_wrappers(&bin.right) else {
        return None;
    };
    if reassigned.contains(rhs.name.as_str()) {
        return None;
    }
    let increasing = match bin.operator {
        BinaryOperator::GreaterEqualThan | BinaryOperator::GreaterThan => true,
        BinaryOperator::LessEqualThan | BinaryOperator::LessThan => false,
        _ => return None,
    };
    let (name, _) = params.iter().find(|(_, &i)| i == idx)?;
    Some(CursorCounter {
        index: idx,
        name: name.clone(),
        increasing,
        limit: Some((*params.get(rhs.name.as_str())?, rhs.name.to_string())),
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
