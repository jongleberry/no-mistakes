use no_mistakes_ts_facts::ast::{js_literal, template_quasi_text};
use oxc_ast::ast::{Expression, TemplateLiteral};
use std::collections::HashMap;

/// The processor parameter the queue checks treat as the active job.
#[derive(Debug, Default, Clone)]
pub struct JobFrame {
    pub object: Option<String>,
    pub name_idents: Vec<String>,
    pub id_idents: Vec<String>,
}

pub fn static_string(expr: &Expression<'_>) -> Option<String> {
    match expr {
        Expression::StringLiteral(value) => Some(js_literal(value).into_owned()),
        Expression::TemplateLiteral(template) => no_substitution_template(template),
        _ => None,
    }
}

pub fn literal_expr(expr: &Expression<'_>, consts: &HashMap<String, String>) -> Option<String> {
    if let Some(value) = static_string(expr) {
        return Some(value);
    }
    match expr {
        Expression::Identifier(id) => consts.get(id.name.as_str()).cloned(),
        _ => None,
    }
}

fn no_substitution_template(template: &TemplateLiteral<'_>) -> Option<String> {
    if !template.expressions.is_empty() {
        return None;
    }
    let mut text = String::new();
    for quasi in &template.quasis {
        quasi.value.cooked?;
        text.push_str(template_quasi_text(quasi).as_ref());
    }
    Some(text)
}

pub fn tracks_job_object(frames: &[JobFrame], expr: &Expression<'_>) -> bool {
    let Expression::Identifier(id) = expr else {
        return false;
    };
    frames
        .iter()
        .any(|frame| frame.object.as_deref() == Some(id.name.as_str()))
}

pub fn tracks_job_token(frames: &[JobFrame], expr: &Expression<'_>) -> bool {
    match expr {
        Expression::Identifier(id) => frames
            .iter()
            .any(|frame| frame.id_idents.iter().any(|name| name == id.name.as_str())),
        Expression::StaticMemberExpression(member) => {
            matches!(member.property.name.as_str(), "id" | "deduplicationId")
                && tracks_job_object(frames, &member.object)
        }
        _ => false,
    }
}
