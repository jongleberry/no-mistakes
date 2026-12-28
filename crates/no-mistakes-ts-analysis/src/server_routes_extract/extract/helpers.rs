use super::{bun_state::BunServeState, const_strings::ConstStringScopes, ServerRouteVisitor};
use crate::server_routes_extract::model::{Binding, FileFacts, Framework};
use oxc_ast::ast::{Argument, BindingPattern, Expression, ModuleExportName, ObjectPropertyKind};
use std::collections::{HashMap, HashSet};
use std::path::Path;

impl<'a> ServerRouteVisitor<'a> {
    pub(super) fn record_initialized_binding(
        &mut self,
        name: &str,
        init: &Expression<'_>,
        commonjs_source: Option<&str>,
    ) {
        self.index_plugin_binding(name, init);
        if self.client_http_module_from_expr(init) || self.client_http_from_expr(init) {
            self.client_http_names.insert(name.to_owned());
        }
        if let Some(source) = commonjs_source {
            self.record_commonjs_module(name, source);
            self.commonjs_plugins
                .insert(name.into(), (source.into(), "default".into()));
        }
        if let Some(binding) = self.binding_from_expr(init) {
            if binding.framework == Framework::Express {
                self.const_strings.mark_router(name);
            }
            self.facts.bindings.insert(name.to_owned(), binding);
        }
        self.bind_hono_chain(name, init);
    }

    pub(super) fn record_default_export(
        &mut self,
        export: &oxc_ast::ast::ExportDefaultDeclaration<'_>,
    ) {
        use oxc_ast::ast::ExportDefaultDeclarationKind as DefaultExport;
        let params = match &export.declaration {
            DefaultExport::FunctionDeclaration(f) => Some(f.params.as_ref()),
            DefaultExport::ArrowFunctionExpression(f) => Some(f.params.as_ref()),
            _ => None,
        };
        self.facts.plugin_name = match &export.declaration {
            DefaultExport::FunctionDeclaration(f) => f.id.as_ref().map(|id| id.name.to_string()),
            _ => default_export_name(&export.declaration),
        };
        self.facts.plugin_receiver = params.and_then(super::fastify::receiver);
        self.hono_default(&export.declaration);
        let local =
            default_export_name(&export.declaration).unwrap_or_else(|| "default".to_string());
        if let Some(expr) = export.declaration.as_expression() {
            self.plugin_wrapper(expr);
            self.bind_hono_chain(&local, expr);
        }
        self.facts.exports.insert("default".to_string(), local);
    }

    pub(super) fn new(
        path: &'a Path,
        source: &'a str,
        program: &oxc_ast::ast::Program<'_>,
    ) -> Self {
        Self {
            path,
            source,
            facts: FileFacts::default(),
            pending_register: None,
            commonjs_function: None,
            direct_statements: HashSet::new(),
            const_strings: ConstStringScopes::new(program),
            express_names: HashSet::new(),
            commonjs_plugins: HashMap::new(),
            plugin_params: HashMap::new(),
            runtime: Default::default(),
            fastify_names: HashSet::new(),
            hono: Default::default(),
            hono_names: HashSet::new(),
            koa_router_names: HashSet::new(),
            path_match_names: HashSet::new(),
            api_server_names: HashSet::new(),
            client_http_names: HashSet::new(),
            named_handler_query_params: HashMap::new(),
            bun: BunServeState::default(),
        }
    }
}

impl Binding {
    pub(super) fn new(framework: Framework, prefix: Option<String>) -> Self {
        Self {
            framework,
            prefixes: prefix.into_iter().collect(),
        }
    }
}

pub(super) fn binding_name(pattern: &BindingPattern<'_>) -> Option<String> {
    if let BindingPattern::BindingIdentifier(id) = pattern {
        return Some(id.name.as_str().to_string());
    }
    None
}

pub(super) fn binding_names(pattern: &BindingPattern<'_>) -> Vec<String> {
    pattern
        .get_binding_identifiers()
        .into_iter()
        .map(|id| id.name.to_string())
        .collect()
}

pub(super) fn first_object_prefix(args: &[Argument<'_>]) -> Option<String> {
    let Argument::ObjectExpression(object) = args.first()? else {
        return None;
    };
    for property in &object.properties {
        if let ObjectPropertyKind::ObjectProperty(property) = property {
            if let (Some("prefix"), Expression::StringLiteral(value)) = (
                no_mistakes_ts_facts::ast::property_key_name(&property.key).as_deref(),
                &property.value,
            ) {
                return Some(no_mistakes_ts_facts::ast::js_literal(value).into_owned());
            }
        }
    }
    None
}

pub(super) fn object_identifier(object: &Expression<'_>) -> Option<String> {
    match object {
        Expression::Identifier(id) => Some(id.name.to_string()),
        Expression::ParenthesizedExpression(expr) => object_identifier(&expr.expression),
        _ => None,
    }
}

pub(super) fn mounted_binding(arg: &Argument<'_>) -> Option<String> {
    let expr = arg.as_expression()?;
    if let Expression::CallExpression(call) = expr {
        match &call.callee {
            Expression::StaticMemberExpression(member)
                if matches!(member.property.name.as_str(), "routes" | "middleware") =>
            {
                return object_identifier(&member.object);
            }
            _ => {}
        }
    }
    object_identifier(expr)
}

pub(super) fn method_name(method: &str) -> String {
    if method == "del" {
        "delete".to_string()
    } else {
        method.to_ascii_lowercase()
    }
}

pub(super) fn default_export_name(
    decl: &oxc_ast::ast::ExportDefaultDeclarationKind<'_>,
) -> Option<String> {
    match decl {
        oxc_ast::ast::ExportDefaultDeclarationKind::Identifier(id) => Some(id.name.to_string()),
        _ => None,
    }
}

pub(super) fn module_export_name(name: &ModuleExportName<'_>) -> String {
    match name {
        ModuleExportName::IdentifierName(id) => id.name.to_string(),
        ModuleExportName::IdentifierReference(id) => id.name.to_string(),
        ModuleExportName::StringLiteral(value) => {
            no_mistakes_ts_facts::ast::js_literal(value).into_owned()
        }
    }
}

pub(super) fn const_string(expr: &Expression<'_>) -> Option<String> {
    match expr {
        Expression::StringLiteral(value) => {
            Some(no_mistakes_ts_facts::ast::js_literal(value).into_owned())
        }
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => Some(
            template
                .quasis
                .iter()
                .filter_map(|quasi| {
                    quasi
                        .value
                        .cooked
                        .map(|_| no_mistakes_ts_facts::ast::template_quasi_text(quasi))
                })
                .collect::<Vec<_>>()
                .join(""),
        ),
        _ => None,
    }
}
