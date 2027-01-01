use oxc_ast::ast::{BindingPattern, Expression, ModuleExportName};
use std::collections::HashMap;

pub(super) use no_mistakes_ts_analysis::ts_queues::values::{
    literal_expr, static_string, JobFrame,
};

pub(super) fn binding_name(pattern: &BindingPattern<'_>) -> Option<String> {
    if let BindingPattern::BindingIdentifier(id) = pattern {
        return Some(id.name.as_str().to_string());
    }
    None
}

#[rustfmt::skip]
pub(super) fn export_name(name: &ModuleExportName<'_>) -> String {
    match name {
        ModuleExportName::IdentifierName(id) => id.name.as_str().to_string(), ModuleExportName::IdentifierReference(id) => id.name.as_str().to_string(),
        ModuleExportName::StringLiteral(value) => no_mistakes_ts_facts::ast::js_literal(value).into_owned(),
    }
}

pub(super) fn is_queue_package(source: &str) -> bool {
    matches!(source, "bullmq" | "glide-mq")
}

pub(crate) fn is_queue_class(source: &str, name: &str) -> bool {
    matches!(name, "Queue" | "TestQueue")
        || (source == "glide-mq" && matches!(name, "Producer" | "Broadcast"))
}

pub(crate) fn is_worker_class(source: &str, name: &str) -> bool {
    matches!(name, "Worker" | "TestWorker") || (source == "glide-mq" && name == "BroadcastWorker")
}

pub(super) fn literal_or_import(
    expr: &Expression<'_>,
    consts: &HashMap<String, String>,
    imports: &HashMap<String, (String, String)>,
) -> (Option<String>, Option<String>) {
    if let Some(value) = literal_expr(expr, consts) {
        return (Some(value), None);
    }
    let Expression::Identifier(id) = expr else {
        return (None, None);
    };
    if imports.contains_key(id.name.as_str()) {
        (None, Some(id.name.to_string()))
    } else {
        (None, None)
    }
}

pub(super) fn processor_path(
    template: &oxc_ast::ast::TemplateLiteral<'_>,
    scoping: Option<&oxc_semantic::Scoping>,
) -> Option<String> {
    let [Expression::Identifier(base)] = template.expressions.as_slice() else {
        return None;
    };
    let reference = scoping?.get_reference(base.reference_id.get()?);
    if base.name != "__dirname" || reference.symbol_id().is_some() {
        return None;
    }
    let [start, end] = template.quasis.as_slice() else {
        return None;
    };
    if !start.value.raw.is_empty() {
        return None;
    }
    let path = end.value.cooked.as_ref()?.as_str()?.strip_prefix('/')?;
    Some(format!("./{path}"))
}
