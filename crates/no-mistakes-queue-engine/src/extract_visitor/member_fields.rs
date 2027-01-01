use super::QueueVisitor;
use crate::class_fields::FIELD_ID;
use crate::extract_model::ProducerBinding;
use crate::facts::class_fields::Owner;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::GetSpan;

impl<'a> QueueVisitor<'a> {
    pub(super) fn instance(&mut self, expr: &Expression<'_>) -> Option<Owner> {
        match expr.get_inner_expression() {
            Expression::ObjectExpression(obj) => Some(Owner::Local(
                *self.fields.owners.indices.get(&obj.span.start)?,
                false,
            )),
            Expression::NewExpression(new) => self.owner(&new.callee, true),
            _ => None,
        }
    }

    fn owner(&mut self, expr: &Expression<'_>, construct: bool) -> Option<Owner> {
        let expr = expr.get_inner_expression();
        if let Expression::Identifier(id) = expr {
            let name = id.name.as_str();
            let symbol = crate::extract_job_id::referenced_symbol(self, id);
            if self.fields.owners.written(name, symbol, self.scoping) {
                return None;
            }
            if let Some(scope) = self.scoping {
                let symbol = symbol?;
                if let Some(&index) = self
                    .fields
                    .owners
                    .indices
                    .get(&scope.symbol_span(symbol).start)
                {
                    return Some(Owner::Local(index, !construct));
                }
            }
            if let Some(binding) = self.lexical_binding(name, id.span.start) {
                if self.scoping.is_none() && binding.scope_depth == 0 {
                    if let Some(&index) = self.facts.class_fields.members.classes.get(name) {
                        return Some(Owner::Local(index, !construct));
                    }
                }
                if construct || self.object_bindings.is_mutated(binding.resolve_at) {
                    return None;
                }
                return self.instance(binding.init?);
            }

            if self
                .facts
                .imports
                .iter()
                .any(|i| i.local == name && i.imported != "*")
            {
                return Some(Owner::Import(name.into(), construct));
            }
            return None;
        }
        if !construct && matches!(expr, Expression::NewExpression(_)) {
            return self.instance(expr);
        }
        let (key, source, export) = self.namespace_member(expr)?;
        if self.fields.owners.written(&key, None, self.scoping) {
            return None;
        }
        self.facts
            .string_imports
            .insert(key.clone(), (source, export));
        Some(Owner::Import(key, construct))
    }

    pub(super) fn member_field(&mut self, expr: &Expression<'_>) -> Option<u32> {
        let Expression::StaticMemberExpression(m) = expr.get_inner_expression() else {
            return None;
        };
        let name = m.property.name.to_string();
        let owner = self.owner(&m.object, false)?;

        if let Owner::Local(index, is_static) = owner {
            let key = if is_static {
                format!("static {name}")
            } else {
                name
            };
            return self
                .facts
                .class_fields
                .members
                .fields
                .get(&(index, key))
                .copied();
        }
        let id = FIELD_ID | m.property.span().start;
        // The same syntax can be a namespace re-export. Preserve that
        // resolution path until we know what the module exports.
        if let Some((reference, source, export)) = self.namespace_member(expr) {
            self.facts
                .string_imports
                .insert(reference.clone(), (source, export));
            self.facts
                .class_fields
                .members
                .namespace
                .insert(id, reference);
        }
        self.facts
            .class_fields
            .members
            .reads
            .insert(id, (owner, name));
        self.fields.maybe_imported.insert(id);
        Some(id)
    }

    pub(super) fn potential_flow(&mut self, binding: &ProducerBinding, call: &CallExpression<'a>) {
        let ProducerBinding::Local(id) = binding else {
            return;
        };
        if !self.facts.class_fields.members.reads.contains_key(id) {
            return;
        }
        if !matches!(
            call.arguments
                .first()
                .and_then(oxc_ast::ast::Argument::as_expression)
                .map(Expression::get_inner_expression),
            Some(Expression::ObjectExpression(_))
        ) {
            return;
        }
        let start = self.facts.producers.len();
        crate::extract_record::record_flow(self, call, false);

        let sites = self.facts.producers.split_off(start);
        self.facts
            .class_fields
            .members
            .flow_calls
            .insert(*id, sites);
    }
}
