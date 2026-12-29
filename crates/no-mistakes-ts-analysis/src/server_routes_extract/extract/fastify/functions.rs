use super::{binding_name, option, ServerRouteVisitor};
use crate::server_routes_extract::model::PluginScope;
use oxc_ast::ast::{Argument, CallExpression, Expression, FormalParameters, Program, Statement};

pub(super) fn scope(call: &CallExpression<'_>) -> PluginScope {
    match call.arguments.get(1) {
        None | Some(Argument::StringLiteral(_)) => PluginScope::Parent,
        Some(Argument::ObjectExpression(obj)) => match option(obj, "encapsulate") {
            Ok(Some(Expression::BooleanLiteral(b))) if b.value => PluginScope::Encapsulated,
            Ok(None | Some(Expression::BooleanLiteral(_))) => PluginScope::Parent,
            _ => PluginScope::Unknown,
        },
        _ => PluginScope::Unknown,
    }
}

impl<'a> ServerRouteVisitor<'a> {
    pub(in crate::server_routes_extract::extract) fn index_plugins<'b>(
        &mut self,
        program: &Program<'_>,
        handlers: impl Iterator<Item = (&'b String, &'a FormalParameters<'a>)>,
    ) {
        for statement in &program.body {
            self.runtime.index_factory(statement);
            match statement {
                Statement::ExpressionStatement(stmt) => self.index_rebindings(&stmt.expression),
                Statement::VariableDeclaration(vars) => {
                    for init in vars
                        .declarations
                        .iter()
                        .filter_map(|decl| decl.init.as_ref())
                    {
                        self.index_rebindings(init);
                    }
                }
                _ => {}
            }
            if let Statement::ExportAllDeclaration(export) = statement {
                if !export.export_kind.is_type() && export.exported.is_none() {
                    self.facts
                        .plugin_stars
                        .push(no_mistakes_ts_facts::ast::js_literal(&export.source).into_owned());
                }
            }
        }
        for (name, params) in handlers {
            self.index_function(name, params);
        }
    }

    // Only plain assignment chains guarantee that their right side executes.
    // Stop at conditional expressions and short-circuiting operators.
    fn index_rebindings(&mut self, mut value: &Expression<'_>) {
        while let Expression::AssignmentExpression(assign) = value.get_inner_expression() {
            if !assign.operator.is_assign() {
                break;
            }
            if assign.left.get_identifier_name() == Some("exports") {
                self.runtime.direct_rebindings.insert(assign.span);
            }
            value = &assign.right;
        }
    }

    // Index the inner function before visiting its body. Each named export
    // may have different encapsulation options, even in the same module.
    pub(in crate::server_routes_extract::extract) fn index_plugin_binding(
        &mut self,
        name: &str,
        init: &Expression<'_>,
    ) {
        match init {
            Expression::FunctionExpression(f) => self.index_nested(&f.params),
            Expression::ArrowFunctionExpression(f) => self.index_nested(&f.params),
            _ if self.const_strings.module_scope() => self.index_wrapped_plugin(name, init),
            _ => {}
        }
    }

    fn index_wrapped_plugin(&mut self, name: &str, init: &Expression<'_>) {
        let Expression::CallExpression(call) = init else {
            return;
        };
        if !self.wrapper_candidate(name, &call.callee) {
            return;
        }
        match call.arguments.first() {
            Some(Argument::ArrowFunctionExpression(f)) => self.index_function(name, &f.params),
            Some(Argument::FunctionExpression(f)) => self.index_function(name, &f.params),
            Some(Argument::Identifier(id)) => {
                if let Some(key) = self.facts.plugin_functions.get(id.name.as_str()).cloned() {
                    self.facts.plugin_functions.insert(name.to_owned(), key);
                }
            }
            _ => return,
        }
        self.facts
            .plugin_scopes
            .insert(name.to_owned(), scope(call));
    }

    pub(in crate::server_routes_extract::extract) fn index_nested(
        &mut self,
        params: &FormalParameters<'_>,
    ) {
        if !self.const_strings.module_scope() {
            self.index_function(&format!("plugin@{}", params.span.start), params);
        }
    }

    fn index_function(&mut self, name: &str, params: &FormalParameters<'_>) {
        if params
            .items
            .first()
            .is_some_and(|p| binding_name(&p.pattern).is_none())
        {
            return;
        }
        let key = format!("plugin@{}", params.span.start);
        self.plugin_params.insert(params.span.start, key.clone());
        self.facts.plugin_functions.insert(name.into(), key);
    }

    pub(super) fn commonjs_function(&mut self, key: &str, value: &Expression<'_>) {
        self.facts.exports.insert(key.into(), key.into());
        match value {
            Expression::Identifier(id) => {
                self.facts.exports.insert(key.into(), id.name.to_string());
            }
            Expression::FunctionExpression(f) => self.index_function(key, &f.params),
            Expression::ArrowFunctionExpression(f) => self.index_function(key, &f.params),
            _ => {}
        }
    }
}

impl ServerRouteVisitor<'_> {
    pub(super) fn plugin_source(&self, expr: &Expression<'_>) -> Option<(String, String)> {
        match expr {
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                if self.const_strings.shadows_module(name) {
                    return self
                        .const_strings
                        .local_function(name)
                        .map(|key| (String::new(), key));
                }
                self.facts
                    .imports
                    .iter()
                    .find(|i| i.local == name)
                    .map(|i| (i.source.clone(), i.imported.clone()))
                    .or_else(|| self.commonjs_plugins.get(name).cloned())
                    .or_else(|| {
                        self.facts
                            .plugin_functions
                            .contains_key(name)
                            .then(|| (String::new(), name.into()))
                    })
            }
            Expression::ImportExpression(import) => {
                Some((super::const_string(&import.source)?, "default".into()))
            }
            Expression::StaticMemberExpression(member) => {
                let (source, _) = self.plugin_source(&member.object)?;
                Some((source, member.property.name.to_string()))
            }
            _ => Some((
                super::super::commonjs::server_module_from_require(expr)?.into_owned(),
                "default".into(),
            )),
        }
    }
}
