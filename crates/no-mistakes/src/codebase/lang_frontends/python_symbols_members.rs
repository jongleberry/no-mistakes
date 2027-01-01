fn collect_class_members(info: &mut PythonClass, body: &[Stmt], conditional: bool) {
    for stmt in body {
        collect_statement_writes(info, stmt);
        if let Stmt::FunctionDef(method) = stmt {
            collect_self_attribute_writes(info, method);
        }
        collect_member_statement(info, stmt, conditional);
    }
}

fn collect_member_statement(info: &mut PythonClass, stmt: &Stmt, conditional: bool) {
    match stmt {
        Stmt::FunctionDef(method) => collect_method_member(info, method, conditional),
        Stmt::ClassDef(class) => {
            info.unknown_methods.insert(class.name.to_string());
        }
        Stmt::Assign(assign) => unknown_target_methods(info, &assign.targets),
        Stmt::AnnAssign(assign) => unknown_target_method(info, &assign.target),
        Stmt::AugAssign(assign) => unknown_target_method(info, &assign.target),
        Stmt::Delete(delete) => unknown_target_methods(info, &delete.targets),
        Stmt::Import(import) => collect_import_member(info, import),
        Stmt::ImportFrom(import) => collect_import_from_member(info, import),
        Stmt::If(if_) => collect_if_members(info, if_),
        Stmt::For(loop_) => collect_for_members(info, loop_),
        Stmt::While(loop_) => collect_while_members(info, loop_),
        Stmt::With(with) => collect_with_members(info, with),
        Stmt::Try(try_) => collect_try_members(info, try_),
        Stmt::Match(match_) => collect_match_members(info, match_),
        _ => {}
    }
}

fn collect_method_member(info: &mut PythonClass, method: &StmtFunctionDef, conditional: bool) {
    // A declaration is queryable even when the branch may not run.
    info.methods.insert(method.name.to_string());
    if conditional {
        info.unknown_methods.insert(method.name.to_string());
        return;
    }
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

fn collect_import_member(info: &mut PythonClass, import: &ruff_python_ast::StmtImport) {
    for alias in &import.names {
        let local = alias.asname.as_ref().map_or_else(
            || alias.name.split('.').next().unwrap(),
            |name| name.as_str(),
        );
        mark_rebound(info, local);
    }
}

fn collect_import_from_member(info: &mut PythonClass, import: &ruff_python_ast::StmtImportFrom) {
    for alias in import
        .names
        .iter()
        .filter(|alias| alias.name.as_str() != "*")
    {
        let local = alias.asname.as_ref().unwrap_or(&alias.name).as_str();
        mark_rebound(info, local);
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
