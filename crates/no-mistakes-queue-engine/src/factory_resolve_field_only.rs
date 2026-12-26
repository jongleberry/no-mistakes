//! Queue names that only class fields make known.
//!
//! Callers through an inherited field, a getter or another object are not read,
//! so a worker on such a queue cannot be called unmatched.
use super::{declared_queue_names, variable_queue_names, FileFacts, ProducerBinding};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// Names from class fields that nothing else declares or enqueues to. Test files
/// count too: a name they declare is known without the fields.
pub(crate) fn field_only_queue_names(facts: &HashMap<PathBuf, FileFacts>) -> HashSet<&str> {
    let mut fields = HashSet::new();
    let mut known = HashSet::new();
    for file in facts.values() {
        known.extend(variable_queue_names(file));
        fields.extend(declared_queue_names(file, true));
        let mut flows = HashMap::<&str, usize>::new();
        for producer in &file.producers {
            match &producer.binding {
                ProducerBinding::Flow(name) => *flows.entry(name).or_default() += 1,
                ProducerBinding::QueueName(name) => {
                    known.insert(name.as_str());
                }
                _ => {}
            }
        }
        for (name, sites) in flows {
            let through_fields = file.class_fields.flow_queues.get(name).copied();
            if sites > through_fields.unwrap_or(0) {
                known.insert(name);
            } else {
                fields.insert(name);
            }
        }
    }
    fields.retain(|name| !known.contains(name));
    fields
}
