use no_mistakes_ts_facts::ast::{js_literal, template_quasi_text};
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{ArrayExpression, Expression, ObjectExpression, ObjectPropertyKind};
use oxc_syntax::operator::LogicalOperator;

pub(super) enum ObjectTopic {
    None,
    Definite(String),
    Abstain(String),
}

#[derive(Default)]
pub(super) struct SubscribeTopics {
    pub definite: Vec<String>,
    pub abstain: Vec<String>,
}

pub(super) fn spread_cannot_set_keys(expr: &Expression<'_>, keys: &[&str]) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::ObjectExpression(obj) => obj.properties.iter().all(|prop| match prop {
            ObjectPropertyKind::ObjectProperty(p) => {
                !p.key.is_computed()
                    && static_property_key_name(&p.key).is_some_and(|k| !keys.contains(&k.as_ref()))
            }
            ObjectPropertyKind::MethodProperty(m) => {
                !m.key.is_computed()
                    && static_property_key_name(&m.key).is_some_and(|k| !keys.contains(&k.as_ref()))
            }
            ObjectPropertyKind::SpreadProperty(s) => spread_cannot_set_keys(&s.argument, keys),
        }),
        Expression::LogicalExpression(l) => match l.operator {
            LogicalOperator::And => spread_cannot_set_keys(&l.right, keys),
            LogicalOperator::Or | LogicalOperator::Coalesce => {
                spread_cannot_set_keys(&l.left, keys) && spread_cannot_set_keys(&l.right, keys)
            }
        },
        Expression::ConditionalExpression(c) => {
            spread_cannot_set_keys(&c.consequent, keys)
                && spread_cannot_set_keys(&c.alternate, keys)
        }
        Expression::NullLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::StringLiteral(_) => true,
        Expression::Identifier(id) => id.name == "undefined",
        _ => false,
    }
}

pub(super) fn object_topic(obj: &ObjectExpression<'_>) -> ObjectTopic {
    let mut topic = ObjectTopic::None;
    for prop in &obj.properties {
        match prop {
            ObjectPropertyKind::ObjectProperty(p)
                if static_property_key_name(&p.key).as_deref() == Some("topic") =>
            {
                topic = match static_topic_literal(unwrap_ts_wrappers(&p.value)) {
                    Some(t) => ObjectTopic::Definite(t),
                    None => ObjectTopic::None,
                };
            }
            ObjectPropertyKind::SpreadProperty(s)
                if !spread_cannot_set_keys(&s.argument, &["topic"]) =>
            {
                topic = match topic {
                    ObjectTopic::Definite(t) | ObjectTopic::Abstain(t) => ObjectTopic::Abstain(t),
                    ObjectTopic::None => ObjectTopic::None,
                };
            }
            _ => {}
        }
    }
    topic
}

pub(super) fn collect_subscribe_topics(arg: &Expression<'_>) -> SubscribeTopics {
    let mut out = SubscribeTopics::default();
    match arg {
        Expression::ObjectExpression(obj) => {
            let mut single = ObjectTopic::None;
            let mut list: (Vec<String>, bool) = (Vec::new(), false);
            for prop in &obj.properties {
                match prop {
                    ObjectPropertyKind::ObjectProperty(p) => {
                        match static_property_key_name(&p.key).as_deref() {
                            Some("topic") => {
                                single = match non_regex_topic(unwrap_ts_wrappers(&p.value)) {
                                    Some(t) => ObjectTopic::Definite(t),
                                    None => ObjectTopic::None,
                                };
                            }
                            Some("topics") => {
                                list = (Vec::new(), false);
                                if let Expression::ArrayExpression(arr) =
                                    unwrap_ts_wrappers(&p.value)
                                {
                                    collect_array_topics(arr, &mut list.0);
                                }
                            }
                            _ => {}
                        }
                    }
                    ObjectPropertyKind::SpreadProperty(s) => {
                        if !spread_cannot_set_keys(&s.argument, &["topic"]) {
                            single = match single {
                                ObjectTopic::Definite(t) | ObjectTopic::Abstain(t) => {
                                    ObjectTopic::Abstain(t)
                                }
                                ObjectTopic::None => ObjectTopic::None,
                            };
                        }
                        if !spread_cannot_set_keys(&s.argument, &["topics"]) {
                            list.1 = true;
                        }
                    }
                    ObjectPropertyKind::MethodProperty(_) => {}
                }
            }
            match single {
                ObjectTopic::Definite(t) => out.definite.push(t),
                ObjectTopic::Abstain(t) => out.abstain.push(t),
                ObjectTopic::None => {}
            }
            if list.1 {
                out.abstain.append(&mut list.0);
            } else {
                out.definite.append(&mut list.0);
            }
        }
        Expression::ArrayExpression(arr) => collect_array_topics(arr, &mut out.definite),
        _ => {}
    }
    out
}

fn collect_array_topics(arr: &ArrayExpression<'_>, out: &mut Vec<String>) {
    for expr in arr.elements.iter().filter_map(|el| el.as_expression()) {
        out.extend(non_regex_topic(unwrap_ts_wrappers(expr)));
    }
}

fn non_regex_topic(expr: &Expression<'_>) -> Option<String> {
    static_topic_literal(expr).filter(|t| !t.starts_with('^') && !t.contains('*'))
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

pub(super) fn line_at(source: &str, start: u32) -> usize {
    let offset = (start as usize).min(source.len());
    source.as_bytes()[..offset]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
        + 1
}

pub(super) fn is_trivial_non_kafka(expr: &Expression<'_>) -> bool {
    match super::kafka_ts_frames::unwrap_expr(expr) {
        Expression::CallExpression(c) => matches!(
            super::kafka_ts_frames::unwrap_expr(&c.callee),
            Expression::StaticMemberExpression(m)
                if super::kafka_ts_packages::HTTP_CHAIN_METHODS.contains(&m.property.name.as_str())
        ),
        Expression::ObjectExpression(_)
        | Expression::ArrayExpression(_)
        | Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_) => true,
        _ => false,
    }
}

pub(super) fn send_and_subscribe_parts<'a>(
    call: &'a oxc_ast::ast::CallExpression<'a>,
) -> Option<(&'a str, &'a Expression<'a>, &'a Expression<'a>)> {
    let Expression::StaticMemberExpression(member) =
        super::kafka_ts_frames::unwrap_expr(&call.callee)
    else {
        return None;
    };
    let first = call
        .arguments
        .first()
        .and_then(|a| a.as_expression())
        .map(unwrap_ts_wrappers)?;
    Some((member.property.name.as_str(), &member.object, first))
}
