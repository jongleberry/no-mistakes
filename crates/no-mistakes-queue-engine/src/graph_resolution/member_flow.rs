use crate::extract_model::{FileFacts, ProducerBinding};

/// Once the imported owner proves a FlowProducer, use its flow nodes in
/// place of the tentative ordinary enqueue.
pub(super) fn activate_flow(file: &mut FileFacts, id: u32) {
    if let Some(mut sites) = file.class_fields.members.flow_calls.remove(&id) {
        let worker = file
            .producers
            .iter()
            .find(|p| matches!(p.binding, ProducerBinding::Local(at) if at == id))
            .and_then(|p| p.worker_index);
        for site in &mut sites {
            site.worker_index = worker;
            if let ProducerBinding::Flow(name) = &site.binding {
                if !site.possible {
                    *file
                        .class_fields
                        .flow_queues
                        .entry(name.clone())
                        .or_default() += 1;
                }
            }
        }
        file.producers.extend(sites);
    }
}
