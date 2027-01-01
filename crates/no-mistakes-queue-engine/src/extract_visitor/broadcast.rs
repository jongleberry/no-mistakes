use super::QueueVisitor;
use crate::extract_helpers::literal_or_import;
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_ast::ast::{Argument, Expression, ObjectPropertyKind};

#[derive(Default)]
pub(crate) struct SubjectFilter {
    pub subjects: Vec<String>,
    pub imports: Vec<String>,
    pub unreadable: bool,
}

impl<'a> QueueVisitor<'a> {
    pub(super) fn is_broadcast_worker_constructor(&self, callee: &Expression<'_>) -> bool {
        if let Some((source, name)) = self.requires.resolve(callee) {
            return source == "glide-mq" && name == "BroadcastWorker";
        }
        if let Expression::StaticMemberExpression(member) = callee.get_inner_expression() {
            if member.property.name == "BroadcastWorker" {
                if let Expression::Identifier(ns) = member.object.get_inner_expression() {
                    return self
                        .namespace_imports
                        .get(ns.name.as_str())
                        .is_some_and(|source| {
                            crate::extract_helpers::is_queue_package(source) && source == "glide-mq"
                        });
                }
            }
            return false;
        }
        let Expression::Identifier(id) = callee.get_inner_expression() else {
            return false;
        };
        self.facts.imports.iter().any(|import| {
            import.local == id.name.as_str()
                && import.imported == "BroadcastWorker"
                && import.source == "glide-mq"
        })
    }

    pub(crate) fn broadcast_subject_filter(&self, arguments: &[Argument<'a>]) -> SubjectFilter {
        let mut filter = SubjectFilter::default();
        if arguments
            .iter()
            .take(3)
            .any(|argument| matches!(argument, Argument::SpreadElement(_)))
        {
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
            match literal_or_import(expression, &self.const_strings, &self.facts.string_imports) {
                (Some(subject), _) => filter.subjects.push(subject),
                (None, Some(local)) => filter.imports.push(local),
                (None, None) => filter.unreadable = true,
            }
        }
    }
}
