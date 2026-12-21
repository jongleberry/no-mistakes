use super::{bun_state::BunServeState, const_strings::ConstStringScopes, ServerRouteVisitor};
use crate::server_routes_extract::model::{Binding, FileFacts, Framework};
use oxc_ast::ast::{Argument, BindingPattern, Expression, ModuleExportName, ObjectPropertyKind};
use std::collections::{HashMap, HashSet};
use std::path::Path;

impl<'a> ServerRouteVisitor<'a> {
    pub(super) fn new(path: &'a Path, source: &'a str) -> Self {
        Self {
            path,
            source,
            facts: FileFacts::default(),
            const_strings: ConstStringScopes::default(),
            express_names: HashSet::new(),
            fastify_names: HashSet::new(),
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
    match pattern {
        BindingPattern::BindingIdentifier(id) => vec![id.name.to_string()],
        BindingPattern::ObjectPattern(object) => {
            let mut names = Vec::new();
            for prop in &object.properties {
                names.extend(binding_names(&prop.value));
            }
            if let Some(rest) = &object.rest {
                names.extend(binding_names(&rest.argument));
            }
            names
        }
        BindingPattern::ArrayPattern(array) => {
            let mut names = Vec::new();
            for element in array.elements.iter().filter_map(|e| e.as_binding_pattern()) {
                names.extend(binding_names(element));
            }
            if let Some(rest) = &array.rest {
                names.extend(binding_names(&rest.argument));
            }
            names
        }
        BindingPattern::AssignmentPattern(assign) => binding_names(&assign.left),
    }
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
