mod evidence;
use super::QueueVisitor;
use crate::class_fields::FIELD_ID;
use crate::extract_model::ProducerBinding;
use crate::facts::class_fields::{Member, Owner};
use oxc_ast::ast::{BindingPattern, CallExpression, Expression};
use oxc_span::GetSpan;

impl<'a> QueueVisitor<'a> {
    pub(super) fn instance(&mut self, expr: &Expression<'_>) -> Option<Owner> {
        match expr.get_inner_expression() {
            Expression::ObjectExpression(obj) => {
                let index = self.fields.owners.indices.get(&obj.span.start);
                Some(index.map_or(Owner::Uncertain, |&i| Owner::Local(i, false)))
            }
            // Static require calls belong to the CommonJS resolver, which
            // also excludes shadowed and reassigned loaders.
            Expression::CallExpression(call)
                if call.callee.is_specific_id("require")
                    && no_mistakes_ts_facts::commonjs::static_source(call).is_some() =>
            {
                None
            }
            Expression::CallExpression(_) => Some(Owner::Uncertain),
            Expression::NewExpression(new) => {
                Some(self.owner(&new.callee, true).unwrap_or(Owner::Uncertain))
            }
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
                let at = scope.symbol_span(symbol).start;
                if let Some(&index) = self.fields.owners.indices.get(&at) {
                    return Some(Owner::Local(index, !construct));
                }
            }
            if let Some(binding) = self.lexical_binding(name, id.span.start) {
                if self.scoping.is_none() && binding.scope_depth == 0 {
                    if let Some(&index) = self.facts.class_fields.members.classes.get(name) {
                        return Some(Owner::Local(index, !construct));
                    }
                }
                if construct
                    || self.fields.owners.mutable.contains(&binding.resolve_at)
                    || self.object_bindings.is_mutated(binding.resolve_at)
                {
                    return Some(Owner::Uncertain);
                }
                let init = binding.init?;
                return match init.get_inner_expression() {
                    // A parameter alias still belongs to the wrapper's argument analysis.
                    Expression::Identifier(alias)
                        if self
                            .lexical_binding(&alias.name, alias.span.start)
                            .is_some_and(|source| source.init.is_none()) =>
                    {
                        None
                    }
                    Expression::Identifier(_) | Expression::ConditionalExpression(_) => {
                        Some(Owner::Uncertain)
                    }
                    _ => self.instance(init),
                };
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
        if !construct {
            if let Some(owner) = self.instance(expr) {
                return Some(owner);
            }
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
                let patterns = &self.fields.owners.mutable_patterns;
                if patterns.contains_key(&binding.resolve_at) {
                    return Some(self.unresolved_member(expr, id.span.start));
                }
                let (BindingPattern::ObjectPattern(pattern), init) = binding.destructuring? else {
                    return None;
                };
                if self.object_bindings.is_mutated(binding.resolve_at) {
                    return Some(self.unresolved_member(init, id.span.start));
                }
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
            let members = &self.facts.class_fields.members;
            match members.field(index, is_static, key.as_deref()) {
                // Returning None for a destructured Set would fall back to
                // treating its bare identifier as a producer.
                Some(Member::Other) => {}
                Some(Member::Candidate(field)) if !self.fields.reassigned.contains(&field) => {
                    return Some(field);
                }
                _ => return Some(self.unresolved_member(base, at)),
            }
        }
        if matches!(owner, Owner::Uncertain) {
            return Some(self.unresolved_member(base, at));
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
        let first = call
            .arguments
            .first()
            .and_then(oxc_ast::ast::Argument::as_expression);
        if !matches!(
            first.map(Expression::get_inner_expression),
            Some(Expression::ObjectExpression(_))
        ) {
            return;
        }
        let start = self.facts.producers.len();
        crate::extract_record::record_flow(self, call, false);

        let sites = self.facts.producers.split_off(start);
        let members = &mut self.facts.class_fields.members;
        members.flow_calls.insert(*id, sites);
    }
}
