use super::{judge_into_facts, stamp};
use crate::boundary::EmptyTestScope;
use crate::extract_model::{
    FileFacts, JobOptionEvidence, JobOptionSite, LocalQueue, ProducerBinding, QueueDefaultOptions,
    RequiredJobOptions,
};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

#[test]
fn stamp_clears_previous_requirements_when_the_selected_config_is_empty() {
    let policy = RequiredJobOptions {
        global: vec!["attempts".to_string()],
        by_queue: BTreeMap::new(),
    };
    let mut facts = HashMap::new();
    let mut file = FileFacts::default();
    file.required_job_options = Some(policy);
    facts.insert(PathBuf::from("widgets.ts"), file.clone());
    stamp(&mut facts, &Default::default());
    let stamped = &facts[Path::new("widgets.ts")];
    assert!(stamped.required_job_options.is_none());
    assert!(file.required_job_options.is_some());
    assert!(std::ptr::eq(&file.imports, &stamped.imports));
}

#[test]
fn unresolved_queue_uses_the_global_list_when_no_queue_overrides_exist() {
    let mut facts = HashMap::new();
    let mut file = FileFacts::default();
    file.required_job_options = Some(RequiredJobOptions {
        global: vec!["attempts".to_string()],
        by_queue: BTreeMap::new(),
    });
    file.job_option_sites = vec![JobOptionSite {
        source: crate::facts::wrapper::OptionSource::Direct,
        line: 3,
        binding: None,
        queue_name: None,
        queue_file: None,
        declaration: None,
        ambiguous_defaults: false,
        unnamed_queue: None,
        job: Some("paint".to_string()),
        evidence: JobOptionEvidence::default(),
    }];
    facts.insert(PathBuf::from("/tmp/widgets.ts"), file);
    facts.insert(PathBuf::from("/tmp/other.ts"), FileFacts::default());
    judge_into_facts(Path::new("/tmp"), &mut facts, &EmptyTestScope);
    let finding = &facts
        .get(Path::new("/tmp/widgets.ts"))
        .unwrap()
        .job_option_findings[0];
    assert_eq!(finding.message, "job options missing attempts");
    assert!(facts
        .get(Path::new("/tmp/other.ts"))
        .unwrap()
        .job_option_findings
        .is_empty());
}

#[test]
fn declaration_miss_and_imported_queue_default_still_report_the_global_key() {
    let path = PathBuf::from("/tmp/queues.ts");
    let mut file = FileFacts::default();
    file.required_job_options = Some(RequiredJobOptions {
        global: vec!["attempts".to_string()],
        by_queue: BTreeMap::new(),
    });
    file.queue_declarations = HashMap::from([(2, LocalQueue::ImportedName("q".to_string()))]);
    file.queue_defaults = vec![QueueDefaultOptions {
        declaration: 2,
        line: 1,
        queue_name: None,
        evidence: JobOptionEvidence::default(),
    }];
    file.job_option_sites = vec![JobOptionSite {
        source: crate::facts::wrapper::OptionSource::Direct,
        line: 9,
        binding: None,
        queue_name: None,
        queue_file: Some(path.clone()),
        declaration: Some(99),
        ambiguous_defaults: false,
        unnamed_queue: None,
        job: Some("paint".to_string()),
        evidence: JobOptionEvidence::default(),
    }];
    let mut facts = HashMap::new();
    facts.insert(path.clone(), file);
    judge_into_facts(Path::new("/tmp"), &mut facts, &EmptyTestScope);
    let judged = facts.get(&path).unwrap();
    assert!(judged.policy_notes.is_empty(), "{:?}", judged.policy_notes);
    assert_eq!(judged.job_option_findings.len(), 1);
    assert_eq!(
        judged.job_option_findings[0].message,
        "job options missing attempts"
    );
}

#[test]
fn unresolved_receiver_abstains_without_queue_overrides() {
    let mut facts = HashMap::new();
    let mut file = FileFacts::default();
    file.required_job_options = Some(RequiredJobOptions {
        global: vec!["attempts".to_string()],
        by_queue: BTreeMap::new(),
    });
    file.job_option_sites = vec![JobOptionSite {
        source: crate::facts::wrapper::OptionSource::Direct,
        line: 4,
        binding: Some(ProducerBinding::Named("tags".to_string())),
        queue_name: None,
        queue_file: None,
        declaration: None,
        ambiguous_defaults: false,
        unnamed_queue: None,
        job: Some("red".to_string()),
        evidence: JobOptionEvidence::default(),
    }];
    facts.insert(PathBuf::from("/tmp/enqueue.ts"), file);
    judge_into_facts(Path::new("/tmp"), &mut facts, &EmptyTestScope);
    let judged = facts.get(Path::new("/tmp/enqueue.ts")).unwrap();
    assert!(judged.job_option_findings.is_empty());
    assert!(judged.policy_notes.is_empty());
}
