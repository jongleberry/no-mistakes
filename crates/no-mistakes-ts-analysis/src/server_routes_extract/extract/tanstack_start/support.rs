use super::TanstackScanner;
use no_mistakes_ts_facts::ast::{member_property_name, property_key_name};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, CallExpression, CatchClause, Class, ClassType,
    Expression, Function, FunctionBody, FunctionType, ObjectPropertyKind, Statement,
    VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};

impl<'a> Visit<'a> for TanstackScanner<'_, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Expression::CallExpression(inner) = unwrap_ts_wrappers(&call.callee) {
            if let Some(path_expr) = self.factory_call_arg(inner, false) {
                if let Some(handlers) = call
                    .arguments
                    .first()
                    .and_then(|arg| arg.as_expression())
                    .and_then(extract_server_handlers_prop)
                {
                    self.record_handlers(call, path_expr, handlers);
                }
            }
        }
        if let Some(member) = unwrap_ts_wrappers(&call.callee).as_member_expression() {
            if member_property_name(member).as_deref() == Some("methods") {
                if let Some(path_expr) = self.server_route_arg(member.object()) {
                    if let Some(handlers) = call.arguments.first().and_then(|a| a.as_expression()) {
                        self.record_handlers(call, path_expr, handlers);
                    }
                }
            }
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        let prev = self.in_var;
        self.in_var = matches!(decl.kind, VariableDeclarationKind::Var);
        walk::walk_variable_declaration(self, decl);
        self.in_var = prev;
    }

    fn visit_variable_declarator(&mut self, decl: &oxc_ast::ast::VariableDeclarator<'a>) {
        if let Some(init) = &decl.init {
            walk::walk_expression(self, init);
        }
        self.note_pattern(&decl.id);
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: oxc_semantic::ScopeFlags) {
        let is_decl = matches!(func.r#type, FunctionType::FunctionDeclaration);
        if is_decl {
            if let Some(id) = &func.id {
                self.note(id.name.as_str());
            }
        }
        self.scopes.push((true, Default::default()));
        if !is_decl {
            if let Some(id) = &func.id {
                self.note(id.name.as_str());
            }
        }
        self.note_params(&func.params);
        walk::walk_function(self, func, flags);
        self.scopes.pop();
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.scopes.push((true, Default::default()));
        self.note_params(&arrow.params);
        walk::walk_arrow_function_expression(self, arrow);
        self.scopes.pop();
    }

    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        self.scopes.push((false, Default::default()));
        if let Some(param) = &clause.param {
            self.note_pattern(&param.pattern);
        }
        walk::walk_catch_clause(self, clause);
        self.scopes.pop();
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        if matches!(class.r#type, ClassType::ClassDeclaration) {
            if let Some(id) = &class.id {
                self.note(id.name.as_str());
            }
            walk::walk_class(self, class);
        } else {
            self.scopes.push((false, Default::default()));
            if let Some(id) = &class.id {
                self.note(id.name.as_str());
            }
            walk::walk_class(self, class);
            self.scopes.pop();
        }
    }

    fn visit_block_statement(&mut self, block: &oxc_ast::ast::BlockStatement<'a>) {
        self.scopes.push((false, Default::default()));
        walk::walk_block_statement(self, block);
        self.scopes.pop();
    }
}

pub(super) fn extract_server_handlers_prop<'a>(
    options: &'a Expression<'a>,
) -> Option<&'a Expression<'a>> {
    let Expression::ObjectExpression(obj) = unwrap_ts_wrappers(options) else {
        return None;
    };
    let server = obj.properties.iter().find_map(|prop| match prop {
        ObjectPropertyKind::ObjectProperty(p)
            if property_key_name(&p.key).as_deref() == Some("server") =>
        {
            Some(unwrap_ts_wrappers(&p.value))
        }
        _ => None,
    })?;
    let Expression::ObjectExpression(server_obj) = server else {
        return None;
    };
    server_obj.properties.iter().find_map(|prop| match prop {
        ObjectPropertyKind::ObjectProperty(p)
            if property_key_name(&p.key).as_deref() == Some("handlers") =>
        {
            Some(&p.value)
        }
        _ => None,
    })
}

pub(super) fn unwrap_handlers_object<'a>(
    expr: &'a Expression<'a>,
) -> Option<&'a oxc_ast::ast::ObjectExpression<'a>> {
    match unwrap_ts_wrappers(expr) {
        Expression::ObjectExpression(obj) => Some(obj),
        Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => returned_handlers_object(body),
            body => unwrap_create_handlers_or_object(body.to_expression()),
        },
        Expression::FunctionExpression(func) => {
            func.body.as_deref().and_then(returned_handlers_object)
        }
        expr => unwrap_create_handlers_or_object(expr),
    }
}

fn returned_handlers_object<'a>(
    body: &'a FunctionBody<'a>,
) -> Option<&'a oxc_ast::ast::ObjectExpression<'a>> {
    body.statements.iter().find_map(|stmt| match stmt {
        Statement::ReturnStatement(ret) => ret
            .argument
            .as_ref()
            .and_then(unwrap_create_handlers_or_object),
        _ => None,
    })
}

fn unwrap_create_handlers_or_object<'a>(
    expr: &'a Expression<'a>,
) -> Option<&'a oxc_ast::ast::ObjectExpression<'a>> {
    match unwrap_ts_wrappers(expr) {
        Expression::ObjectExpression(obj) => Some(obj),
        Expression::CallExpression(call)
            if matches!(
                unwrap_ts_wrappers(&call.callee),
                Expression::Identifier(id) if id.name == "createHandlers"
            ) =>
        {
            let arg = call.arguments.first()?.as_expression()?;
            match unwrap_ts_wrappers(arg) {
                Expression::ObjectExpression(obj) => Some(obj),
                _ => None,
            }
        }
        _ => None,
    }
}
