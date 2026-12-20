use super::supports_ordering;
use crate::extract_model::{FileFacts, LocalQueue, QueueLibrary};
use crate::types::JobKey;
use std::collections::HashMap;
use std::path::PathBuf;

fn job(path: &str) -> JobKey {
    JobKey {
        queue_file: PathBuf::from(path),
        queue_name: "maintenance".to_string(),
        job: "daily".to_string(),
    }
}

fn facts(libraries: &[Option<QueueLibrary>]) -> HashMap<PathBuf, FileFacts> {
    let queue_file = PathBuf::from("queues.ts");
    let mut file = FileFacts::default();
    for (index, library) in libraries.iter().enumerate() {
        let declaration = index as u32;
        file.queue_declarations
            .insert(declaration, LocalQueue::Known("maintenance".to_string()));
        if let Some(library) = library {
            file.queue_declaration_libraries
                .insert(declaration, *library);
        }
    }
    HashMap::from([(queue_file, file)])
}

#[test]
fn proven_bullmq_only_queues_do_not_use_ordering_lanes() {
    assert!(!supports_ordering(
        &facts(&[Some(QueueLibrary::BullMq)]),
        &job("queues.ts"),
    ));
}

#[test]
fn glide_or_unknown_queue_construction_keeps_ordering_lanes() {
    assert!(supports_ordering(
        &facts(&[Some(QueueLibrary::GlideMq)]),
        &job("queues.ts"),
    ));
    assert!(supports_ordering(&facts(&[None]), &job("queues.ts")));
    assert!(supports_ordering(
        &facts(&[Some(QueueLibrary::BullMq), None]),
        &job("queues.ts"),
    ));
}

#[test]
fn missing_or_unmatched_queue_definitions_do_not_prove_bullmq() {
    assert!(supports_ordering(&HashMap::new(), &job("queues.ts")));
    let mut by_file = facts(&[Some(QueueLibrary::BullMq)]);
    let file = by_file.get_mut(&PathBuf::from("queues.ts")).unwrap();
    file.queue_declarations.remove(&0);
    file.queue_declaration_libraries.remove(&0);
    file.queue_declarations
        .insert(9, LocalQueue::Known("other".to_string()));
    file.queue_declaration_libraries
        .insert(9, QueueLibrary::BullMq);
    assert!(supports_ordering(&by_file, &job("queues.ts")));
}
