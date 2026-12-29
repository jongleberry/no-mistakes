fn collect_class_members(info: &mut PythonClass, body: &[Stmt], conditional: bool) {
    for stmt in body {
        collect_statement_writes(info, stmt);
        if let Stmt::FunctionDef(method) = stmt {
            collect_self_attribute_writes(info, method);
        }
        match stmt {
            Stmt::FunctionDef(method) if !conditional => {
                info.methods.insert(method.name.to_string());
                if method.name.as_str() == "__class_getitem__" {
                    if identity_subscript_method(method) {
                        info.identity_subscript = true;
                    } else {
                        info.unknown_methods.insert(method.name.to_string());
                    }
                }
                let proven_descriptor = !method.decorator_list.is_empty()
                    && method.decorator_list.iter().all(|decorator| {
                        dotted(&decorator.expression)
                            .is_some_and(|name| name == "staticmethod" || name == "classmethod")
                    });
                if !method.decorator_list.is_empty() && !proven_descriptor {
                    info.unknown_methods.insert(method.name.to_string());
                }
            }
            Stmt::FunctionDef(method) => {
                info.unknown_methods.insert(method.name.to_string());
            }
            Stmt::ClassDef(class) => {
                info.unknown_methods.insert(class.name.to_string());
            }
            Stmt::Assign(assign) => unknown_target_methods(info, &assign.targets),
            Stmt::AnnAssign(assign) => unknown_target_method(info, &assign.target),
            Stmt::AugAssign(assign) => unknown_target_method(info, &assign.target),
            Stmt::Delete(delete) => unknown_target_methods(info, &delete.targets),
            Stmt::Import(import) => {
                for alias in &import.names {
                    let local = alias.asname.as_ref().map_or_else(
                        || alias.name.split('.').next().unwrap(),
                        |name| name.as_str(),
                    );
                    mark_rebound(info, local);
                }
            }
            Stmt::ImportFrom(import) => {
                for alias in &import.names {
                    if alias.name.as_str() != "*" {
                        let local = alias.asname.as_ref().unwrap_or(&alias.name).as_str();
                        mark_rebound(info, local);
                    }
                }
            }
            Stmt::If(if_) => {
                collect_class_members(info, &if_.body, true);
                for clause in &if_.elif_else_clauses {
                    collect_class_members(info, &clause.body, true);
                }
            }
            Stmt::For(loop_) => {
                unknown_target_method(info, &loop_.target);
                collect_class_members(info, &loop_.body, true);
                collect_class_members(info, &loop_.orelse, true);
            }
            Stmt::While(loop_) => {
                collect_class_members(info, &loop_.body, true);
                collect_class_members(info, &loop_.orelse, true);
            }
            Stmt::With(with) => {
                for item in &with.items {
                    if let Some(target) = &item.optional_vars {
                        unknown_target_method(info, target);
                    }
                }
                collect_class_members(info, &with.body, true);
            }
            Stmt::Try(try_) => {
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
            Stmt::Match(match_) => {
                for case in &match_.cases {
                    unknown_pattern_methods(info, &case.pattern);
                    collect_class_members(info, &case.body, true);
                }
            }
            _ => {}
        }
    }
}

fn identity_subscript_method(method: &StmtFunctionDef) -> bool {
    if !method.decorator_list.is_empty() || method.body.len() != 1 {
        return false;
    }
    let Some(parameter) = method
        .parameters
        .posonlyargs
        .iter()
        .chain(&method.parameters.args)
        .next()
    else {
        return false;
    };
    matches!(
        method.body.first(),
        Some(Stmt::Return(return_)) if matches!(
            return_.value.as_deref(),
            Some(Expr::Name(name)) if name.id.as_str() == parameter.parameter.name.as_str()
        )
    )
}

fn mark_rebound(info: &mut PythonClass, name: &str) {
    info.unknown_methods.insert(name.to_owned());
    info.rebound_members.insert(name.to_owned());
}

fn collect_statement_writes(info: &mut PythonClass, stmt: &Stmt) {
    let mut scan = NamedWriteScan::default();
    scan.visit_stmt(stmt);
    for name in scan.names {
        mark_rebound(info, &name);
    }
}

fn unknown_pattern_methods(info: &mut PythonClass, pattern: &ruff_python_ast::Pattern) {
    use ruff_python_ast::{MappingPatternItem, Pattern};
    match pattern {
        Pattern::MatchAs(as_) => {
            if let Some(pattern) = &as_.pattern {
                unknown_pattern_methods(info, pattern);
            }
            if let Some(name) = &as_.name {
                mark_rebound(info, name.as_str());
            }
        }
        Pattern::MatchStar(star) => {
            if let Some(name) = &star.name {
                mark_rebound(info, name.as_str());
            }
        }
        Pattern::MatchSequence(sequence) => {
            for pattern in &sequence.patterns {
                unknown_pattern_methods(info, pattern);
            }
        }
        Pattern::MatchMapping(mapping) => {
            for item in &mapping.items {
                match item {
                    MappingPatternItem::KeyPatternPair { pattern, .. } => {
                        unknown_pattern_methods(info, pattern);
                    }
                    MappingPatternItem::Rest(name) => mark_rebound(info, name.as_str()),
                }
            }
        }
        Pattern::MatchClass(class) => {
            for item in &class.arguments.items {
                unknown_pattern_methods(info, item.pattern());
            }
        }
        Pattern::MatchOr(or) => {
            for pattern in &or.patterns {
                unknown_pattern_methods(info, pattern);
            }
        }
        Pattern::MatchValue(_) | Pattern::MatchSingleton(_) => {}
    }
}

fn unknown_target_methods(info: &mut PythonClass, targets: &[Expr]) {
    for target in targets {
        unknown_target_method(info, target);
    }
}

fn unknown_target_method(info: &mut PythonClass, target: &Expr) {
    match target {
        Expr::Name(name) => mark_rebound(info, name.id.as_str()),
        Expr::Tuple(tuple) => unknown_target_methods(info, &tuple.elts),
        Expr::List(list) => unknown_target_methods(info, &list.elts),
        Expr::Starred(star) => unknown_target_method(info, &star.value),
        _ => {}
    }
}
