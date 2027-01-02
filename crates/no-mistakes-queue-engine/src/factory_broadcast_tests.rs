use super::{implementation_shape, Shape};
use crate::extract_model::{FileFacts, WorkerSite};
use std::collections::HashMap;
use std::path::PathBuf;

fn worker(
    line: usize,
    broadcast: bool,
    subjects: &[&str],
    unreadable: bool,
    options_parameter: Option<usize>,
) -> WorkerSite {
    WorkerSite {
        file: PathBuf::from("factory.mts"),
        library: None,
        line,
        queue_name: None,
        queue_name_import: None,
        broadcast,
        broadcast_uncertain: false,
        worker_factory: None,
        broadcast_options_parameter: options_parameter,
        subjects: subjects
            .iter()
            .map(|subject| (*subject).to_owned())
            .collect(),
        subject_imports: Vec::new(),
        subjects_unreadable: unreadable,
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

fn owner(workers: Vec<WorkerSite>) -> HashMap<PathBuf, FileFacts> {
    let mut file = FileFacts::default();
    for index in 0..workers.len() {
        file.forwarding
            .constructors
            .insert(index, "createWorker".to_owned());
    }
    file.workers = workers;
    HashMap::from([(PathBuf::from("factory.mts"), file)])
}

fn shape_for(workers: Vec<WorkerSite>) -> Option<Shape> {
    implementation_shape(
        &owner(workers),
        PathBuf::from("factory.mts").as_path(),
        "createWorker",
    )
}

#[test]
fn plain_worker_forwarding_needs_no_broadcast_shape() {
    assert!(shape_for(vec![worker(3, false, &[], false, None)]).is_none());
}

#[test]
fn mixed_worker_kinds_are_uncertain() {
    assert!(matches!(
        shape_for(vec![
            worker(3, false, &[], false, None),
            worker(5, true, &["orders.*"], false, None),
        ]),
        Some(Shape::Uncertain)
    ));
}

#[test]
fn a_forwarded_options_parameter_keeps_its_index() {
    assert!(matches!(
        shape_for(vec![worker(3, true, &[], false, Some(1))]),
        Some(Shape::Forwarded(1))
    ));
}

#[test]
fn conflicting_fixed_filters_are_unreadable() {
    assert!(matches!(
        shape_for(vec![
            worker(3, true, &["orders.*"], false, None),
            worker(5, true, &["audit.>"], false, None),
        ]),
        Some(Shape::Unreadable)
    ));
}

#[test]
fn identical_fixed_filters_are_fixed() {
    assert!(matches!(
        shape_for(vec![
            worker(3, true, &["orders.*"], false, None),
            worker(5, true, &["orders.*"], false, None),
        ]),
        Some(Shape::Fixed(subjects)) if subjects == ["orders.*"]
    ));
}

#[test]
fn an_unreadable_implementation_filter_is_unreadable() {
    assert!(matches!(
        shape_for(vec![worker(3, true, &[], true, None)]),
        Some(Shape::Unreadable)
    ));
}
