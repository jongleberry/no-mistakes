use super::QueueVisitor;
use crate::class_fields::FIELD_ID;
use crate::extract_model::ProducerBinding;
use crate::facts::class_fields::Owner;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression};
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
                return Some(Owner::Uncertain);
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
                if self.fields.owners.mutable.contains(&binding.resolve_at)
                    || self.object_bindings.is_mutated(binding.resolve_at)
                {
                    return Some(Owner::Uncertain);
                }
                if construct {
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
            return Some(Owner::Uncertain);
        }
        self.facts
            .string_imports
            .insert(key.clone(), (source, export));
        Some(Owner::Import(key, construct))
    }

    pub(super) fn member_field(&mut self, expr: &Expression<'_>) -> Option<u32> {
        let (base, key, at) = match expr.get_inner_expression() {
            Expression::StaticMemberExpression(m) => (
                &m.object,
                Some(m.property.name.to_string()),
                m.property.span.start,
            ),
            Expression::ComputedMemberExpression(m) => (
                &m.object,
                no_mistakes_ts_facts::ast::computed_property_name(m).map(|s| s.into_owned()),
                m.expression.span().start,
            ),
            Expression::Identifier(id) => {
                let binding = self.lexical_binding(&id.name, id.span.start)?;
                let (BindingPattern::ObjectPattern(pattern), init) = binding.destructuring? else {
                    return None;
                };
                let prop = pattern.properties.iter().find(|p| {
                    p.value
                        .get_binding_identifier()
                        .is_some_and(|b| b.span.start == binding.resolve_at)
                })?;
                let key =
                    no_mistakes_ts_facts::ast::property_key_name(&prop.key).map(|s| s.to_string());
                (init, key, id.span.start)
            }
            _ => return None,
        };
        let owner = self.owner(base, false)?;
        let id = FIELD_ID | at;
        if let Owner::Local(index, is_static) = owner {
            let fields = self.fields.ids.get(index)?;
            if let Some(name) = key {
                let key = if is_static {
                    format!("static {name}")
                } else {
                    name
                };
                let field = *self.facts.class_fields.members.fields.get(&(index, key))?;
                if !self.fields.reassigned.contains(&field) {
                    return Some(field);
                }
            } else if fields.is_empty() {
                return None;
            }
            self.facts.class_fields.unresolved.insert(id);
            self.fields.broadcast_types.insert(id);
            return Some(id);
        }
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
            .insert(id, (owner, key));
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
