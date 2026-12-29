fn collect_class_members(info: &mut PythonClass, body: &[Stmt], conditional: bool) {
    for stmt in body {
        match stmt {
            Stmt::FunctionDef(method) if !conditional => {
                info.methods.insert(method.name.to_string());
            }
            Stmt::FunctionDef(method) => {
                info.unknown_methods.insert(method.name.to_string());
            }
            Stmt::Assign(assign) => unknown_target_methods(info, &assign.targets),
            Stmt::AnnAssign(assign) => unknown_target_method(info, &assign.target),
            Stmt::AugAssign(assign) => unknown_target_method(info, &assign.target),
            Stmt::Delete(delete) => unknown_target_methods(info, &delete.targets),
            Stmt::If(if_) => {
                collect_class_members(info, &if_.body, true);
                for clause in &if_.elif_else_clauses {
                    collect_class_members(info, &clause.body, true);
                }
            }
            Stmt::For(loop_) => {
                collect_class_members(info, &loop_.body, true);
                collect_class_members(info, &loop_.orelse, true);
            }
            Stmt::While(loop_) => {
                collect_class_members(info, &loop_.body, true);
                collect_class_members(info, &loop_.orelse, true);
            }
            Stmt::With(with) => collect_class_members(info, &with.body, true),
            Stmt::Try(try_) => {
                collect_class_members(info, &try_.body, true);
                for handler in &try_.handlers {
                    let ruff_python_ast::ExceptHandler::ExceptHandler(handler) = handler;
                    collect_class_members(info, &handler.body, true);
                }
                collect_class_members(info, &try_.orelse, true);
                collect_class_members(info, &try_.finalbody, true);
            }
            Stmt::Match(match_) => {
                for case in &match_.cases {
                    collect_class_members(info, &case.body, true);
                }
            }
            _ => {}
        }
    }
}

fn unknown_target_methods(info: &mut PythonClass, targets: &[Expr]) {
    for target in targets {
        unknown_target_method(info, target);
    }
}

fn unknown_target_method(info: &mut PythonClass, target: &Expr) {
    match target {
        Expr::Name(name) => {
            info.unknown_methods.insert(name.id.to_string());
        }
        Expr::Tuple(tuple) => unknown_target_methods(info, &tuple.elts),
        Expr::List(list) => unknown_target_methods(info, &list.elts),
        Expr::Starred(star) => unknown_target_method(info, &star.value),
        _ => {}
    }
}

