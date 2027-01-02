use super::QueueVisitor;
use crate::class_fields::FIELD_ID;
use crate::extract_factory::note_self_dedup;
use crate::extract_model::ProducerBinding;
use crate::extract_record::{record_enqueue, record_flow};
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::GetSpan;

impl<'a> QueueVisitor<'a> {
    pub(crate) fn receiver_replaced(&self, binding: &ProducerBinding) -> bool {
        matches!(binding, ProducerBinding::Local(at) if self.object_bindings.is_replaced(*at))
    }

    pub(super) fn note_enqueue_call(&mut self, call: &CallExpression<'a>) {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return;
        };
        let method = member.property.name.as_str();
        if !matches!(method, "add" | "addAndWait" | "addBulk" | "publish") {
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
        let body = self.facts.returned.is_body(call.span.start);
        let binding = if body {
            ProducerBinding::Unknown
        } else if let Some(binding) = self.enqueue_receiver(method, &member.object, call.span.start)
        {
            binding
        } else {
            return;
        };
        if method == "add" {
            self.potential_flow(&binding, call);
        }
        let possible = self.receiver_replaced(&binding);
        let recorded = self.facts.producers.len();
        if method == "add"
            && matches!(binding, ProducerBinding::Local(at) if self.flow_bindings.contains(&at))
        {
            record_flow(self, call, possible);
            // A queue that only a flow field names is not judged for unmatched workers.
            if let ProducerBinding::Local(FIELD_ID..) = binding {
                for producer in &self.facts.producers[recorded..] {
                    if producer.possible {
                        continue;
                    }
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
                crate::string_name::Names {
                    bindings: &self.object_bindings,
                    scoping: self.scoping,
                },
                &mut self.facts,
                call,
            );
            for site in &mut self.facts.producers[recorded..] {
                site.possible = possible;
            }
            // The captured receiver is unknown here, but the body still
            // supplies local checks and the ordering key for each sender.
            if body {
                crate::enqueue_wrapper::returned::hold(self, call.span.start, recorded);
            } else if matches!(binding, ProducerBinding::Unknown) {
                return;
            }
            self.hold_imported_notes(&binding, |visitor| {
                if method == "addBulk" {
                    crate::extract_debounce::check_bulk_call(visitor, call);
                } else if method != "publish" {
                    note_self_dedup(visitor, call, recorded);
                    crate::single_flight::note_ordering_key(visitor, call, 2, recorded);
                }
            });
        }
        self.stamp_worker(recorded);
    }

    pub(crate) fn identifier_receiver(
        &mut self,
        id: &oxc_ast::ast::IdentifierReference<'_>,
        expr: &Expression<'_>,
        at: u32,
    ) -> ProducerBinding {
        self.member_field(expr)
            .map(ProducerBinding::Local)
            .unwrap_or_else(|| self.producer_binding(&id.name, at))
    }

    fn enqueue_receiver(
        &mut self,
        method: &str,
        value: &Expression<'a>,
        at: u32,
    ) -> Option<ProducerBinding> {
        let asserted = method == "publish"
            && self
                .fields
                .broadcast_types
                .contains(&value.get_inner_expression().span().start);
        let value = if method == "publish" {
            value.get_inner_expression()
        } else {
            value
        };
        if let Some(load) = self.requires.resolve(value) {
            return self.required_receiver(value, load, None);
        }
        if let Expression::Identifier(id) = value {
            if method == "publish" {
                if let Some(crate::extract_model::LocalQueue::ImportedQueue(key)) =
                    self.import_reference(value)
                {
                    return Some(ProducerBinding::Named(key));
                }
            }
            let binding = self.identifier_receiver(id, value, at);
            if method == "publish" {
                if let Some(local) = self.lexical_binding(&id.name, id.span.start) {
                    let declaration = local.resolve_at;
                    if asserted
                        || local.destructuring.is_some_and(|(_, init)| {
                            matches!(init.get_inner_expression(), Expression::CallExpression(_))
                        })
                    {
                        self.fields.broadcast_types.insert(declaration);
                    } else if let Some(init) = local.init {
                        self.note_publish_result(declaration, init);
                    }
                    if let Some(imports) = self.fields.imported_types.get(&id.span.start).cloned() {
                        self.fields
                            .imported_types
                            .entry(declaration)
                            .or_default()
                            .extend(imports);
                    }
                }
            }
            return Some(binding);
        }
        if method == "publish" {
            return self
                .publish_result(value)
                .or_else(|| self.member_receiver(value, at));
        }
        if matches!(method, "add" | "addAndWait") && self.imported_factory_result(value) {
            return Some(ProducerBinding::Unknown);
        }
        self.member_receiver(value, at)
    }

    // An imported function can return a queue without being a configured
    // factory. Its export identity says nothing about the returned queue.
    pub(crate) fn imported_factory_result(&self, receiver: &Expression<'_>) -> bool {
        let Expression::CallExpression(call) = receiver.get_inner_expression() else {
            return false;
        };
        let callee = call.callee.get_inner_expression();
        let local = |source: &str| source.starts_with("./") || source.starts_with("../");
        if let Some((source, _)) = self.requires.resolve(callee) {
            return local(&source);
        }
        let Expression::Identifier(id) = callee else {
            return false;
        };
        let name = id.name.as_str();
        self.facts
            .imports
            .iter()
            .any(|import| import.local == name && local(&import.source))
            && !self.queue_name_index.contains_key(name)
            && self.lexical_binding(name, id.span.start).is_none()
    }
}
