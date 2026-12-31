use no_mistakes_ts_facts::ast::{js_literal, template_quasi_text};
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{ArrayExpression, Expression, ObjectExpression, ObjectPropertyKind};
use std::path::Path;

pub(crate) fn kafka_ts_scan_fallback(
    path: &Path,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Option<super::kafka_ts::KafkaTsFacts> {
    if !matches!(
        super::kafka::KafkaFile::from_path(path),
        super::kafka::KafkaFile::TypeScript
    ) {
        return None;
    }
    let source = crate::codebase::ts_source::SourceStore::read_any_encoding(Some(sources), path)
        .map_err(|error| {
            sources.record_unread_source(path, super::source_text::SourceLanguage::Queue, &error);
        })
        .ok()?;
    Some(super::kafka_ts::extract_from_source(&source, path))
}

pub(super) fn object_topic(obj: &ObjectExpression<'_>) -> Option<String> {
    let mut topic = None;
    for prop in &obj.properties {
        match prop {
            ObjectPropertyKind::ObjectProperty(p)
                if static_property_key_name(&p.key).as_deref() == Some("topic") =>
            {
                topic = static_topic_literal(unwrap_ts_wrappers(&p.value));
            }
            ObjectPropertyKind::SpreadProperty(_) => topic = None,
            ObjectPropertyKind::ObjectProperty(_) | ObjectPropertyKind::MethodProperty(_) => {}
        }
    }
    topic
}

pub(super) fn collect_subscribe_topics(arg: &Expression<'_>, out: &mut Vec<String>) {
    match arg {
        Expression::ObjectExpression(obj) => {
            for prop in &obj.properties {
                let ObjectPropertyKind::ObjectProperty(p) = prop else {
                    continue;
                };
                match static_property_key_name(&p.key).as_deref() {
                    Some("topic") => push_non_regex(unwrap_ts_wrappers(&p.value), out),
                    Some("topics") => {
                        if let Expression::ArrayExpression(arr) = unwrap_ts_wrappers(&p.value) {
                            collect_array_topics(arr, out);
                        }
                    }
                    _ => {}
                }
            }
        }
        Expression::ArrayExpression(arr) => collect_array_topics(arr, out),
        _ => {}
    }
}

fn collect_array_topics(arr: &ArrayExpression<'_>, out: &mut Vec<String>) {
    for expr in arr.elements.iter().filter_map(|el| el.as_expression()) {
        push_non_regex(unwrap_ts_wrappers(expr), out);
    }
}

fn push_non_regex(expr: &Expression<'_>, out: &mut Vec<String>) {
    if let Some(topic) =
        static_topic_literal(expr).filter(|t| !t.starts_with('^') && !t.contains('*'))
    {
        out.push(topic);
    }
}

pub(super) fn static_topic_literal(expr: &Expression<'_>) -> Option<String> {
    let value = match expr {
        Expression::StringLiteral(literal) => js_literal(literal).into_owned(),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
            let q = t.quasis.first()?;
            q.value.cooked.as_ref()?;
            template_quasi_text(q).into_owned()
        }
        _ => return None,
    };
    (!value.is_empty() && !value.contains(['\r', '\n'])).then_some(value)
}
