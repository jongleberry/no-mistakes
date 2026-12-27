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

    // Index the inner function before visiting its body. Each named export
    // may have different encapsulation options, even in the same module.
    pub(in crate::server_routes_extract::extract) fn index_wrapped_plugin(
        &mut self,
        name: &str,
        init: &Expression<'_>,
    ) {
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

    // Parameter spelling is local to the callback. Give its registrations a
    // distinct mount key even when another export uses the same parameter.
    pub(in crate::server_routes_extract::extract) fn visit_plugin(
        &mut self,
        params: &FormalParameters<'_>,
        walk: impl FnOnce(&mut Self),
    ) {
        let Some(key) = self.plugin_params.get(&params.span.start).cloned() else {
            return walk(self);
        };
        let Some(name) = params.items.first().and_then(|p| binding_name(&p.pattern)) else {
            return walk(self);
        };
        let f = &self.facts;
        let starts = (
            f.routes.len(),
            f.plugin_routes.len(),
            f.plugin_mounts.len(),
            f.autoloads.len(),
            f.register_callbacks.len(),
        );
        walk(self);
        let rename = |binding: &mut String| {
            if *binding == name {
                binding.clone_from(&key);
            }
        };
        let f = &mut self.facts;
        for route in &mut f.routes[starts.0..] {
            if matches!(
                route.framework,
                super::Framework::Fastify | super::Framework::Heuristic
            ) {
                rename(&mut route.binding);
            }
        }
        for (parent, _, site) in &mut f.plugin_routes[starts.1..] {
            rename(parent);
            if let Some(site) = site {
                rename(&mut site.binding);
            }
        }
        for plugin in &mut f.plugin_mounts[starts.2..] {
            rename(&mut plugin.parent);
        }
        for load in &mut f.autoloads[starts.3..] {
            rename(&mut load.parent);
        }
        for callback in &mut f.register_callbacks[starts.4..] {
            rename(&mut callback.parent);
        }
    }
}

impl ServerRouteVisitor<'_> {
    pub(super) fn plugin_source(&self, expr: &Expression<'_>) -> Option<(String, String)> {
        match expr {
            Expression::Identifier(id) => {
                let name = id.name.as_str();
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
