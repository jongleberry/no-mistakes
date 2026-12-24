use super::QueueVisitor;
use crate::class_fields::FIELD_ID;
use crate::extract_factory::note_self_dedup;
use crate::extract_model::ProducerBinding;
use crate::extract_record::{record_enqueue, record_flow};
use oxc_ast::ast::{CallExpression, Expression};

impl<'a> QueueVisitor<'a> {
    pub(super) fn note_enqueue_call(&mut self, call: &CallExpression<'a>) {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return;
        };
        let method = member.property.name.as_str();
        if !matches!(method, "add" | "addBulk") {
            return;
        }
        let binding = if let Expression::Identifier(object) = &member.object {
            self.producer_binding(object.name.as_str(), call.span.start)
        } else if let Some(field) = self.field_binding(&member.object) {
            field
        } else if let Some(binding) = self.imported_member_binding(&member.object) {
            let Some((namespace, _)) = binding.split_once('.') else {
                return;
            };
            if matches!(
                self.producer_binding(namespace, call.span.start),
                ProducerBinding::Local(_)
            ) {
                return;
            }
            ProducerBinding::Named(binding)
        } else {
            return;
        };
        let recorded = self.facts.producers.len();
        if method == "add"
            && matches!(binding, ProducerBinding::Local(at) if self.flow_bindings.contains(&at))
        {
            record_flow(
                self.path,
                self.source,
                &self.const_strings,
                &mut self.facts,
                call,
            );
            // A queue that only a flow field names is not judged for unmatched workers.
            if let ProducerBinding::Local(FIELD_ID..) = binding {
                for producer in &self.facts.producers[recorded..] {
                    if let ProducerBinding::Flow(queue) = &producer.binding {
                        let flows = &mut self.facts.class_fields.flow_queues;
                        *flows.entry(queue.clone()).or_default() += 1;
                    }
                }
            }
        } else {
            record_enqueue(
                &binding,
                method,
                self.path,
                self.source,
                &self.const_strings,
                &mut self.facts,
                call,
            );
            self.hold_imported_notes(&binding, |visitor| {
                if method == "addBulk" {
                    crate::extract_debounce::check_bulk_call(visitor, call);
                } else {
                    note_self_dedup(visitor, call, recorded);
                    crate::single_flight::note_ordering_key(visitor, call, 2, recorded);
                }
            });
        }
        self.stamp_worker(recorded);
    }
}
