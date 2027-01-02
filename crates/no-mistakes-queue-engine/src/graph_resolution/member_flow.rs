use crate::extract_model::{FileFacts, ProducerBinding};

/// Only replace a tentative enqueue when we actually collected flow nodes.
/// An opaque tree has no entry and a cyclic tree can leave an empty one.
pub(super) fn activate_flow(file: &mut FileFacts, id: u32) -> bool {
    let binding = ProducerBinding::Local(id);
    let tentative = file.producers.iter().find(|p| p.binding == binding);
    let worker = tentative.and_then(|p| p.worker_index);
    if tentative.is_none() && file.opaque_priority_bindings.contains(&binding) {
        // Bulk extraction has no producer for an opaque array or unnamed
        // elements. The option site still identifies the unreadable send.
        if let Some(site) = file
            .job_option_sites
            .iter()
            .find(|s| s.binding.as_ref() == Some(&binding))
        {
            let line = site.line;
            file.diagnostics
                .push((line, "dynamic or unresolved queue producer".into()));
        }
    }
    let Some(mut sites) = file.class_fields.members.flow_calls.remove(&id) else {
        return false;
    };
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
    let activated = !sites.is_empty();
    file.producers.extend(sites);
    activated
}
