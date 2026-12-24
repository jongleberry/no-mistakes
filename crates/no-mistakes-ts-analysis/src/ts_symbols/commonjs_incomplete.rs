use oxc_ast::ast::{
    AssignmentExpression, BlockStatement, CallExpression, CatchClause, ForInStatement,
    ForOfStatement, ForStatement, Function, ArrowFunctionExpression,
};
use oxc_ast_visit::{walk, Visit};

fn is_unshadowed_ident(expr: &Expression<'_>, target: &str, shadowed: bool) -> bool {
    !shadowed && matches!(expr.get_inner_expression(), Expression::Identifier(id) if id.name == target)
}

fn is_unshadowed_module_exports(expr: &Expression<'_>, module_shadowed: bool) -> bool {
    if module_shadowed {
        return false;
    }
    match expr.get_inner_expression() {
        Expression::StaticMemberExpression(member) => {
            is_unshadowed_ident(&member.object, "module", false) && member.property.name == "exports"
        }
        Expression::ComputedMemberExpression(member) => {
            is_unshadowed_ident(&member.object, "module", false)
                && static_string_expr(&member.expression).as_deref() == Some("exports")
        }
        _ => false,
    }
}

fn is_active_cjs_root_expr(expr: &Expression<'_>, shadowed: &ShadowedCjs, exports_detached: bool) -> bool {
    is_unshadowed_module_exports(expr, shadowed.module)
        || (!exports_detached && is_unshadowed_ident(expr, "exports", shadowed.exports))
}

fn is_unenumerable_cjs_target(left: &AssignmentTarget<'_>, shadowed: &ShadowedCjs, exports_detached: bool) -> bool {
    let Some(SimpleAssignmentTarget::ComputedMemberExpression(member)) =
        left.as_simple_assignment_target()
    else {
        return false;
    };
    static_string_expr(&member.expression).is_none()
        && is_active_cjs_root_expr(&member.object, shadowed, exports_detached)
}

fn targets_active_cjs(left: &AssignmentTarget<'_>, shadowed: &ShadowedCjs, exports_detached: bool) -> bool {
    let Some(simple) = left.as_simple_assignment_target() else {
        return false;
    };
    match simple {
        SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
            id.name == "exports" && !shadowed.exports && !exports_detached
        }
        SimpleAssignmentTarget::StaticMemberExpression(member) => {
            (is_unshadowed_ident(&member.object, "module", shadowed.module) && member.property.name == "exports")
                || is_active_cjs_root_expr(&member.object, shadowed, exports_detached)
        }
        SimpleAssignmentTarget::ComputedMemberExpression(member) => {
            (is_unshadowed_ident(&member.object, "module", shadowed.module)
                && static_string_expr(&member.expression).as_deref() == Some("exports"))
                || is_active_cjs_root_expr(&member.object, shadowed, exports_detached)
        }
        _ => false,
    }
}

fn is_incomplete_cjs_call(call: &CallExpression<'_>, shadowed: &ShadowedCjs, exports_detached: bool) -> bool {
    let Some(callee) = call.callee.get_inner_expression().as_member_expression() else {
        return false;
    };
    let Expression::Identifier(obj) = callee.object().get_inner_expression() else {
        return false;
    };
    let Some(prop) = callee.static_property_name().and_then(|name| name.as_str()) else {
        return false;
    };
    let Some(first_arg) = call.arguments.first().and_then(|arg| arg.as_expression()) else {
        return false;
    };
    if !is_active_cjs_root_expr(first_arg, shadowed, exports_detached) {
        return false;
    }
    match (obj.name.as_str(), prop) {
        ("Object", "assign") => call.arguments.len() >= 2,
        ("Object", "defineProperties") => true,
        ("Object", "defineProperty") | ("Reflect", "defineProperty") => {
            let is_es_module = call
                .arguments
                .get(1)
                .and_then(|arg| arg.as_expression())
                .and_then(static_string_expr)
                .as_deref()
                == Some("__esModule");
            !is_es_module
        }
        _ => false,
    }
}

fn scan_nested_incomplete_cjs(program: &Program<'_>, shadowed: &ShadowedCjs, cjs: &mut CjsExportState) {
    let mut visitor = CjsIncompleteVisitor {
        frames: vec![(shadowed.exports, shadowed.module)],
        incomplete: false,
    };
    for stmt in &program.body {
        if visitor.incomplete {
            break;
        }
        match stmt {
            Statement::ExpressionStatement(expr_stmt) => {
                let mut current = expr_stmt.expression.get_inner_expression();
                if let Expression::CallExpression(call) = current {
                    visitor.visit_expression(&call.callee);
                    for arg in &call.arguments {
                        visitor.visit_argument(arg);
                    }
                    continue;
                }
                while let Expression::AssignmentExpression(assign) = current {
                    current = assign.right.get_inner_expression();
                    if assign.operator != AssignmentOperator::Assign {
                        break;
                    }
                }
                visitor.visit_expression(current);
            }
            _ => visitor.visit_statement(stmt),
        }
    }
    if visitor.incomplete {
        cjs.mark_overwritten();
    }
}

struct CjsIncompleteVisitor {
    frames: Vec<(bool, bool)>,
    incomplete: bool,
}

impl CjsIncompleteVisitor {
    fn current(&self) -> (bool, bool) {
        *self.frames.last().unwrap_or(&(false, false))
    }
    fn with_shadow_frame(&mut self, f: impl FnOnce(&mut Self)) {
        if self.incomplete {
            return;
        }
        let (e, m) = self.current();
        self.frames.push((e, m));
        f(self);
        self.frames.pop();
    }
    fn record_pat(&mut self, pat: &BindingPattern<'_>) {
        let mut sh = ShadowedCjs { exports: self.current().0, module: self.current().1, require: false };
        sh.record_binding(pat);
        if let Some(last) = self.frames.last_mut() {
            *last = (sh.exports, sh.module);
        }
    }
    fn record_name(&mut self, name: &str) {
        if let Some(last) = self.frames.last_mut() {
            match name {
                "exports" => last.0 = true,
                "module" => last.1 = true,
                _ => {}
            }
        }
    }
    fn record_block_decls(&mut self, stmts: &[Statement<'_>]) {
        for stmt in stmts {
            match stmt {
                Statement::VariableDeclaration(var) if var.kind != VariableDeclarationKind::Var => {
                    for decl in &var.declarations { self.record_pat(&decl.id); }
                }
                Statement::FunctionDeclaration(f) => if let Some(id) = &f.id { self.record_name(id.name.as_str()); },
                Statement::ClassDeclaration(c) => if let Some(id) = &c.id { self.record_name(id.name.as_str()); },
                _ => {}
            }
        }
    }
    fn record_var_decls(&mut self, stmts: &[Statement<'_>]) {
        for stmt in stmts {
            match stmt {
                Statement::VariableDeclaration(var) if var.kind == VariableDeclarationKind::Var => {
                    for decl in &var.declarations { self.record_pat(&decl.id); }
                }
                Statement::BlockStatement(b) => self.record_var_decls(&b.body),
                Statement::IfStatement(i) => {
                    self.record_var_decls(std::slice::from_ref(&i.consequent));
                    if let Some(alt) = &i.alternate { self.record_var_decls(std::slice::from_ref(alt)); }
                }
                Statement::TryStatement(t) => {
                    self.record_var_decls(&t.block.body);
                    if let Some(h) = &t.handler { self.record_var_decls(&h.body.body); }
                    if let Some(f) = &t.finalizer { self.record_var_decls(&f.body); }
                }
                _ => {}
            }
        }
    }
}

include!("commonjs_incomplete_visit.rs");
