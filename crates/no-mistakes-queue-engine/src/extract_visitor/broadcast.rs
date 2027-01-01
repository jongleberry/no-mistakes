use super::QueueVisitor;
use crate::extract_helpers::static_string;
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_ast::ast::{Argument, Expression, ObjectPropertyKind};

#[derive(Default)]
pub(crate) struct SubjectFilter {
    pub subjects: Vec<String>,
    pub imports: Vec<String>,
    pub unreadable: bool,
}

pub(super) fn spread_before_options(arguments: &[Argument<'_>]) -> bool {
    arguments
        .iter()
        .take(3)
        .any(|arg| matches!(arg, Argument::SpreadElement(_)))
}

impl<'a> QueueVisitor<'a> {
    pub fn is_queue_constructor(&self, expr: &Expression<'_>) -> bool {
        if let Some(imported) = self.broadcast_import(expr, "Broadcast") {
            return imported;
        }
        self.requires.resolve(expr).is_some_and(|(source, name)| {
            crate::extract_helpers::is_queue_package(&source)
                && crate::extract_helpers::is_queue_class(&source, &name)
        }) || self.namespace_queue_source(expr).is_some()
            || matches!(expr, Expression::Identifier(id) if self.queue_classes.contains(id.name.as_str()))
    }

    pub fn is_worker_constructor(&self, expr: &Expression<'_>) -> bool {
        if let Some(imported) = self.broadcast_import(expr, "BroadcastWorker") {
            return imported;
        }
        self.requires.resolve(expr).is_some_and(|(source, name)| {
            crate::extract_helpers::is_queue_package(&source)
                && crate::extract_helpers::is_worker_class(&source, &name)
        }) || crate::extract_worker_rate_limit::is_worker_constructor_callee(self, expr)
    }

    // A shadowed constructor must not fall through to ordinary queue/worker handling.
    fn broadcast_import(&self, callee: &Expression<'_>, class: &str) -> Option<bool> {
        let root = match callee.get_inner_expression() {
            Expression::StaticMemberExpression(member) if member.property.name == class => {
                let Expression::Identifier(ns) = member.object.get_inner_expression() else {
                    return None;
                };
                if self.namespace_imports.get(ns.name.as_str())? != "glide-mq" {
                    return None;
                }
                &member.object
            }
            Expression::Identifier(id)
                if self.facts.imports.iter().any(|import| {
                    import.local == id.name.as_str()
                        && import.imported == class
                        && import.source == "glide-mq"
                }) =>
            {
                callee
            }
            _ => return None,
        };
        Some(self.scoping.is_none() || crate::extract_job_id::is_imported_callee(self, root))
    }

    pub(crate) fn is_broadcast_constructor(&self, callee: &Expression<'_>, class: &str) -> bool {
        if let Some((source, name)) = self.requires.resolve(callee) {
            return source == "glide-mq" && name == class;
        }
        self.broadcast_import(callee, class).unwrap_or(false)
    }

    pub(crate) fn broadcast_subject_filter(&self, arguments: &[Argument<'a>]) -> SubjectFilter {
        let mut filter = SubjectFilter::default();
        if spread_before_options(arguments) {
            filter.unreadable = true;
            return filter;
        }
        let Some(options) = arguments
            .get(2)
            .and_then(Argument::as_expression)
            .map(Expression::get_inner_expression)
        else {
            return filter;
        };
        let Expression::ObjectExpression(object) = options else {
            filter.unreadable = true;
            return filter;
        };
        let mut seen = false;
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                filter.unreadable = true;
                continue;
            };
            let Some(key) = static_property_key_name(&property.key) else {
                filter.unreadable = true;
                continue;
            };
            if key != "subjects" {
                continue;
            }
            if seen {
                filter.unreadable = true;
                continue;
            }
            seen = true;
            self.read_subject_array(&property.value, &mut filter);
        }
        filter.subjects.sort();
        filter.subjects.dedup();
        filter.imports.sort();
        filter.imports.dedup();
        filter
    }

    fn read_subject_array(&self, value: &Expression<'a>, filter: &mut SubjectFilter) {
        let value = value.get_inner_expression();
        if matches!(value, Expression::Identifier(id) if id.name == "undefined") {
            return;
        }
        let Expression::ArrayExpression(array) = value else {
            filter.unreadable = true;
            return;
        };
        for element in &array.elements {
            let Some(expression) = element
                .as_expression()
                .map(Expression::get_inner_expression)
            else {
                filter.unreadable = true;
                continue;
            };
            let subject = match expression {
                Expression::Identifier(id) => self.lexical_name(&id.name, id.span.start, 0),
                _ => (static_string(expression), None),
            };
            match subject {
                (Some(subject), _) => filter.subjects.push(subject),
                (None, Some(local)) => filter.imports.push(local),
                (None, None) => filter.unreadable = true,
            }
        }
    }
}
