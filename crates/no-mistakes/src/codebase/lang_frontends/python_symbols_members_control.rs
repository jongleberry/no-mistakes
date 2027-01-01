fn collect_if_members(info: &mut PythonClass, if_: &ruff_python_ast::StmtIf) {
    collect_class_members(info, &if_.body, true);
    for clause in &if_.elif_else_clauses {
        collect_class_members(info, &clause.body, true);
    }
}

fn collect_for_members(info: &mut PythonClass, loop_: &ruff_python_ast::StmtFor) {
    unknown_target_method(info, &loop_.target);
    collect_class_members(info, &loop_.body, true);
    collect_class_members(info, &loop_.orelse, true);
}

fn collect_while_members(info: &mut PythonClass, loop_: &ruff_python_ast::StmtWhile) {
    collect_class_members(info, &loop_.body, true);
    collect_class_members(info, &loop_.orelse, true);
}

fn collect_with_members(info: &mut PythonClass, with: &ruff_python_ast::StmtWith) {
    for item in &with.items {
        if let Some(target) = &item.optional_vars {
            unknown_target_method(info, target);
        }
    }
    collect_class_members(info, &with.body, true);
}

fn collect_try_members(info: &mut PythonClass, try_: &ruff_python_ast::StmtTry) {
    collect_class_members(info, &try_.body, true);
    for handler in &try_.handlers {
        let ruff_python_ast::ExceptHandler::ExceptHandler(handler) = handler;
        if let Some(name) = &handler.name {
            mark_rebound(info, name.as_str());
        }
        collect_class_members(info, &handler.body, true);
    }
    collect_class_members(info, &try_.orelse, true);
    collect_class_members(info, &try_.finalbody, true);
}

fn collect_match_members(info: &mut PythonClass, match_: &ruff_python_ast::StmtMatch) {
    for case in &match_.cases {
        unknown_pattern_methods(info, &case.pattern);
        collect_class_members(info, &case.body, true);
    }
}
