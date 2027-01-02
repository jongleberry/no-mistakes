use super::{apply_update, Update};
use crate::extract_model::{FileFacts, ProducerSite, WorkerSite};
use std::collections::HashMap;
use std::path::PathBuf;

fn path() -> PathBuf {
    PathBuf::from("queue.mts")
}

fn worker(queue_name: Option<&str>) -> WorkerSite {
    WorkerSite {
        file: path(),
        library: None,
        line: 1,
        queue_name: queue_name.map(str::to_string),
        queue_name_import: None,
        broadcast: false,
        broadcast_uncertain: false,
        worker_factory: None,
        broadcast_options_parameter: None,
        subjects: Vec::new(),
        subject_imports: Vec::new(),
        subjects_unreadable: false,
        jobs: Vec::new(),
        job_imports: Vec::new(),
        dynamic_dispatch: false,
        processor_specifier: None,
        processor_file: None,
        sweep_calls: Vec::new(),
        wildcard: true,
        local_processor: false,
        dispatch_read: false,
        dispatch_uncertain: false,
        class_worker: false,
    }
}

fn producer(job: Option<&str>) -> ProducerSite {
    ProducerSite {
        file: path(),
        line: 1,
        binding: crate::extract_model::ProducerBinding::Named("q".to_string()),
        job: job.map(str::to_string),
        job_import: None,
        raw_job: None,
        worker_index: None,
        ordering_key: None,
        possible: false,
        job_possible: false,
        scheduler_start: None,
        dedup_case: None,
        self_dedup: false,
        glide_only: false,
        broadcast_publish: false,
        priority: crate::extract_model::EnqueuePriority::Unprioritized,
    }
}

#[test]
fn stale_updates_do_not_overwrite_resolved_names() {
    let mut facts = HashMap::new();
    let mut file = FileFacts::default();
    file.queue_bindings
        .insert("q".to_string(), "old".to_string());
    file.queue_exports
        .insert("q".to_string(), "old".to_string());
    file.workers.push(worker(Some("named")));
    file.producers.push(producer(Some("kept")));
    facts.insert(path(), file);
    let missing = PathBuf::from("missing.mts");

    assert!(!apply_update(
        &mut facts,
        Update::Binding {
            file: missing.clone(),
            binding: "q".into(),
            queue_name: "new".into(),
        }
    ));
    assert!(!apply_update(
        &mut facts,
        Update::Export {
            file: missing.clone(),
            exported: "q".into(),
            queue_name: "new".into(),
        }
    ));
    assert!(!apply_update(
        &mut facts,
        Update::Worker {
            file: missing.clone(),
            index: 0,
            queue_name: "new".into(),
        }
    ));
    assert!(!apply_update(
        &mut facts,
        Update::Worker {
            file: path(),
            index: 3,
            queue_name: "new".into(),
        }
    ));
    assert!(!apply_update(
        &mut facts,
        Update::Worker {
            file: path(),
            index: 0,
            queue_name: "new".into(),
        }
    ));
    assert!(!apply_update(
        &mut facts,
        Update::ProducerJob {
            file: missing,
            index: 0,
            job: "other".into(),
        }
    ));
    assert!(!apply_update(
        &mut facts,
        Update::ProducerJob {
            file: path(),
            index: 3,
            job: "other".into(),
        }
    ));
    assert!(!apply_update(
        &mut facts,
        Update::ProducerJob {
            file: path(),
            index: 0,
            job: "other".into(),
        }
    ));

    let file = &facts[&path()];
    assert_eq!(file.queue_bindings["q"], "old");
    assert_eq!(file.queue_exports["q"], "old");
    assert_eq!(file.workers[0].queue_name.as_deref(), Some("named"));
    assert_eq!(file.producers[0].job.as_deref(), Some("kept"));
    assert!(!apply_update(
        &mut facts,
        Update::Binding {
            file: path(),
            binding: "q".into(),
            queue_name: "new".into(),
        }
    ));
    assert!(!apply_update(
        &mut facts,
        Update::Export {
            file: path(),
            exported: "q".into(),
            queue_name: "new".into(),
        }
    ));
}
