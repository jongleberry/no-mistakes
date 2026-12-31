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
        if let Some(factory) = self
            .current_factory()
            .filter(|_| method == "add" && self.forwards_enqueue(&member.object, &call.arguments))
            .map(|factory| factory.name.clone())
        {
            self.facts.forwarding.producers.insert(
                crate::source::line_number(self.source, call.span.start),
                factory,
            );
        }
        let binding = if let Some(load) = self.requires.resolve(&member.object) {
            let Some(binding) = self.required_receiver(&member.object, load, None) else {
                return;
            };
            binding
        } else if let Expression::Identifier(object) = &member.object {
            self.producer_binding(object.name.as_str(), call.span.start)
        } else if let Some(binding) = self.member_receiver(&member.object, call.span.start) {
            binding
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
