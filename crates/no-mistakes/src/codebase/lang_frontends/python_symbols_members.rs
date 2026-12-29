fn collect_class_members(info: &mut PythonClass, body: &[Stmt], conditional: bool) {
    for stmt in body {
        collect_statement_writes(info, stmt);
        match stmt {
            Stmt::FunctionDef(method) if !conditional => {
                info.methods.insert(method.name.to_string());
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
                    let local = alias
                        .asname
                        .as_ref()
                        .map_or_else(|| alias.name.split('.').next().unwrap(), |name| name.as_str());
                    info.unknown_methods.insert(local.to_owned());
                }
            }
            Stmt::ImportFrom(import) => {
                for alias in &import.names {
                    if alias.name.as_str() != "*" {
                        let local = alias.asname.as_ref().unwrap_or(&alias.name).as_str();
                        info.unknown_methods.insert(local.to_owned());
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
                        info.unknown_methods.insert(name.to_string());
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

fn collect_statement_writes(info: &mut PythonClass, stmt: &Stmt) {
    let mut scan = NamedWriteScan::default();
    scan.visit_stmt(stmt);
    info.unknown_methods.extend(scan.names);
}

#[derive(Default)]
struct NamedWriteScan {
    names: BTreeSet<String>,
}

impl<'a> Visitor<'a> for NamedWriteScan {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if matches!(stmt, Stmt::FunctionDef(_) | Stmt::ClassDef(_)) {
            return;
        }
        walk_stmt(self, stmt);
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Named(named) => {
                if let Expr::Name(name) = named.target.as_ref() {
                    self.names.insert(name.id.to_string());
                }
                walk_expr(self, expr);
            }
            Expr::Lambda(_) => {}
            _ => walk_expr(self, expr),
        }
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
                info.unknown_methods.insert(name.to_string());
            }
        }
        Pattern::MatchStar(star) => {
            if let Some(name) = &star.name {
                info.unknown_methods.insert(name.to_string());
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
                    MappingPatternItem::Rest(name) => {
                        info.unknown_methods.insert(name.to_string());
                    }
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
        Expr::Name(name) => {
            info.unknown_methods.insert(name.id.to_string());
        }
        Expr::Tuple(tuple) => unknown_target_methods(info, &tuple.elts),
        Expr::List(list) => unknown_target_methods(info, &list.elts),
        Expr::Starred(star) => unknown_target_method(info, &star.value),
        _ => {}
    }
}
