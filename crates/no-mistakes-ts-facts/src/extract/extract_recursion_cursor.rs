fn detect_recursive_capped_cursor(
    stmts: &[Statement<'_>],
    params: &FxHashMap<String, usize>,
    reassigned: &FxHashSet<String>,
    out: &mut FxHashMap<u32, u32>,
) {
    let mut counter_info: Option<(usize, String, bool)> = None;
    let mut page_reads: Vec<(String, u32, String)> = Vec::new();
    for stmt in stmts {
        if let Statement::IfStatement(if_stmt) = stmt {
            if stmt_always_exits(&if_stmt.consequent) {
                if let Some(info) = cursor_exit_counter(&if_stmt.test, params, reassigned) {
                    counter_info = Some(info);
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
    let (Some((counter_idx, counter_name, increasing)), false) =
        (counter_info, page_reads.is_empty())
    else {
        return;
    };
    struct CallFinder<'a> {
        counter_idx: usize,
        counter_name: &'a str,
        increasing: bool,
        params: &'a FxHashMap<String, usize>,
        page_reads: &'a [(String, u32, String)],
        out: &'a mut FxHashMap<u32, u32>,
    }
    impl<'a> Visit<'a> for CallFinder<'_> {
        fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
            if let Some(counter_arg) = call
                .arguments
                .get(self.counter_idx)
                .and_then(Argument::as_expression)
            {
                if steps_counter(counter_arg, self.counter_name, self.increasing) {
                    for (res_name, read_offset, cursor_param) in self.page_reads {
                        if let Some(&cursor_idx) = self.params.get(cursor_param.as_str()) {
                            if let Some(cursor_arg) = call
                                .arguments
                                .get(cursor_idx)
                                .and_then(Argument::as_expression)
                            {
                                if cursor_result_member(cursor_arg, res_name) {
                                    self.out.insert(call.span.start, *read_offset);
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            walk::walk_call_expression(self, call);
        }
        fn visit_function(&mut self, _: &Function<'a>, _: oxc_syntax::scope::ScopeFlags) {}
        fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    }
    let mut finder = CallFinder {
        counter_idx,
        counter_name: &counter_name,
        increasing,
        params,
        page_reads: &page_reads,
        out,
    };
    for stmt in stmts {
        finder.visit_statement(stmt);
    }
}

fn cursor_exit_counter(
    test: &Expression<'_>,
    params: &FxHashMap<String, usize>,
    reassigned: &FxHashSet<String>,
) -> Option<(usize, String, bool)> {
    let mut guards = Vec::new();
    extract_guards_from_expr(test, params, reassigned, false, &mut guards);
    for g in guards {
        let increasing = match g.kind {
            ParamGuardKind::Gte(_) | ParamGuardKind::Gt(_) if g.prop.is_none() => true,
            ParamGuardKind::Lte(_) | ParamGuardKind::Lt(_) if g.prop.is_none() => false,
            _ => continue,
        };
        if let Some((name, _)) = params.iter().find(|(_, &idx)| idx == g.param_index) {
            return Some((g.param_index, name.clone(), increasing));
        }
    }
    let Expression::BinaryExpression(bin) = crate::syntax_helpers::unwrap_ts_wrappers(test) else {
        return None;
    };
    let (idx, None) = param_ref(&bin.left, params, reassigned)? else {
        return None;
    };
    let Expression::Identifier(rhs) = crate::syntax_helpers::unwrap_ts_wrappers(&bin.right) else {
        return None;
    };
    if !params.contains_key(rhs.name.as_str()) {
        return None;
    }
    let increasing = match bin.operator {
        BinaryOperator::GreaterEqualThan | BinaryOperator::GreaterThan => true,
        BinaryOperator::LessEqualThan | BinaryOperator::LessThan => false,
        _ => return None,
    };
    let (name, _) = params.iter().find(|(_, &i)| i == idx)?;
    Some((idx, name.clone(), increasing))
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
