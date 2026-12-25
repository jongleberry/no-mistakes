mod catalog;
mod collisions;
mod kafka_languages;
mod lang;
mod prepared;
mod projection;
mod related;
pub(crate) mod session_lang;
mod shared_facts;
mod workspace_exports;

use super::*;
use crate::config::v2::schema::{
    JobRetentionKey, JobStateAsRecordConfig, ProjectWaitScopes, QueueFactoryRoles,
    QueueIncludeTestsConfig, UnboundedJobRetentionConfig,
};
use crate::config::v2::{load_v2_config, NoMistakesConfig};
use std::collections::HashMap;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop")
        .join(name)
        .join("fixture")
}

#[test]
fn missing_tsconfig_returns_error() {
    let err = analyze_project(
        &fixture("basic"),
        Some(&fixture("basic").join("missing.json")),
        &[],
    )
    .unwrap_err();
    let context = err.to_string();
    assert!(
        context.contains("loading tsconfig") && context.contains("missing.json"),
        "{context}"
    );
    let chain = format!("{err:#}");
    assert!(
        chain.contains("No such file") || chain.contains("os error"),
        "{chain}"
    );
}

#[test]
fn missing_root_with_shared_facts_returns_empty_report() {
    let root = fixture("does-not-exist");
    let facts = crate::codebase::check_facts::CheckFactMap::default();
    let report = analyze_project_with_facts(&root, None, &[], &facts).unwrap();
    assert!(report.edges.is_empty());
    assert!(report.producers.is_empty());
    assert!(report.workers.is_empty());
}

#[test]
fn shared_facts_filter_excludes_non_matching_files() {
    let root = fixture("basic");
    let files = crate::codebase::ts_source::discover_files(&root, &[]);
    let facts = crate::codebase::check_facts::collect_check_facts(
        &root,
        files,
        crate::codebase::check_facts::CheckFactPlan {
            queue: true,
            ..Default::default()
        },
    );
    let report =
        analyze_project_with_facts(&root, None, &["worker.ts".to_string()], &facts).unwrap();
    assert!(report.edges.is_empty());
    assert!(report.check.is_empty());
    assert!(!report.workers.is_empty());
}

#[test]
fn ignored_queue_processor_is_not_resolved_from_disk() {
    let fixture = crate::test_support::materialize_gitignore_fixture("transitive-visibility");
    let report = analyze_project(fixture.path(), None, &[]).unwrap();
    assert!(report
        .workers
        .iter()
        .any(|worker| worker.file == "queue/worker.ts" && worker.processor_file.is_none()));
}

#[test]
fn custom_factory_respected_in_check_mode_shared_facts() {
    use crate::codebase::check_facts::tests::compatibility::collect_file_facts_with_session_and_sources;
    use crate::codebase::check_facts::CheckFactPlan;

    let root = fixture("custom-factory");
    let queue_file = root.join("queues/notifications.ts");
    let plan = CheckFactPlan {
        queue: true,
        queue_factory_names: vec!["createQueue".to_string()],
        ..Default::default()
    };
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let inventory = std::sync::Arc::new(crate::codebase::ts_source::FileInventory::from_paths(
        std::slice::from_ref(&queue_file),
    ));
    let sources = crate::codebase::ts_source::SourceStore::new(inventory);
    let facts = collect_file_facts_with_session_and_sources(
        &session,
        &root,
        &queue_file,
        &plan,
        None,
        &sources,
        false,
    )
    .expect("should collect facts for queue file");
    let queue_facts = facts
        .ts
        .queue_project
        .clone()
        .expect("queue facts should be present");
    assert_eq!(
        queue_facts.queue_exports.get("notificationsQueue"),
        Some(&"notifications".to_string()),
    );
}

#[test]
fn empty_queue_globs_are_reported_from_v2_and_fragment_configs() {
    let roles_report = analyze_project(&fixture("factory-roles"), None, &[]).unwrap();
    assert!(roles_report
        .check
        .iter()
        .any(|f| f.kind == "empty-glob" && f.message.contains("missing/*.ts")));
    let frag_report = analyze_project(&fixture("fragment-glob"), None, &[]).unwrap();
    let finding = frag_report
        .check
        .iter()
        .find(|f| f.kind == "empty-glob")
        .expect("missing queue glob should be reported");
    assert_eq!(finding.file, ".no-mistakes/projects/backend.yml");
    assert_eq!(finding.line, 5);
}

#[test]
fn object_form_factories_round_trip_and_prefixed_globs_are_judged() {
    let yaml = r#"
version: 2
projects:
  backend:
    root: pkg
    queues:
      enqueues: [pkg, pkg/already/*.ts, nested/*.ts, "["]
      workers: []
queues:
  factories:
    queue:
      - createQueue
      - callee: makeQueue
        name: 1
    enqueue:
      - callee: createEnqueueFunction
        queue: 0
        job: 1
    worker:
      - callee: createWorker
        name: 0
        processor: 1
"#;
    let config: NoMistakesConfig = serde_yaml::from_str(yaml).unwrap();
    let mut roles = config.queues.factories.clone();
    roles.merge(&roles.clone()).unwrap();
    assert_eq!(roles.queue.len(), 2);
    assert_eq!(
        roles
            .queue
            .iter()
            .find(|f| f.callee == "makeQueue")
            .unwrap()
            .name,
        1
    );
    let serialized = serde_yaml::to_string(&config).unwrap();
    let reparsed: NoMistakesConfig = serde_yaml::from_str(&serialized).unwrap();
    assert_eq!(config.queues.factories, reparsed.queues.factories);

    let list_cfg: NoMistakesConfig =
        serde_yaml::from_str("version: 2\nqueues:\n  factories: [createQueue, makeQueue]\n")
            .unwrap();
    let list_ser = serde_yaml::to_string(&list_cfg).unwrap();
    assert!(list_ser.contains("- createQueue"));
    let list_re: NoMistakesConfig = serde_yaml::from_str(&list_ser).unwrap();
    assert_eq!(list_cfg.queues.factories, list_re.queues.factories);

    let root = PathBuf::from("/repo");
    let mut facts = HashMap::new();
    super::globs::record_empty_globs(
        &root,
        &config,
        &crate::codebase::rules::source_store_for_files(&[]),
        &[
            root.join("pkg/already/job.ts"),
            root.join("outside.ts"),
            PathBuf::from("/other/pkg/already/job.ts"),
        ],
        &mut facts,
    );
    let messages: Vec<String> = facts
        .values()
        .flat_map(|f| f.checks.iter().map(|c| c.message.clone()))
        .collect();
    // Not `pkg/already/*.ts`, which matches, nor `[`, which does not compile.
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert!(messages.iter().any(|m| m.contains("pkg/nested/*.ts")));
    assert!(messages.iter().any(|m| m.contains("queue glob 'pkg'")));
}

#[test]
fn conflicting_factory_indexes_are_rejected_and_wait_scopes_attached() {
    for (yaml, needle) in [
        ("version: 2\nqueues:\n  factories:\n    queue:\n      - { callee: createQueue, name: 0 }\n      - { callee: createQueue, name: 1 }\n", "conflicting queue"),
        ("version: 2\nqueues:\n  factories:\n    enqueue:\n      - { callee: enqueueJob, queue: 0, job: 1 }\n      - { callee: enqueueJob, queue: 0, job: 2 }\n", "conflicting enqueue"),
        ("version: 2\nqueues:\n  factories:\n    worker:\n      - { callee: createWorker, name: 0, processor: 1 }\n      - { callee: createWorker, name: 1, processor: 1 }\n", "conflicting worker"),
    ] {
        let err = serde_yaml::from_str::<NoMistakesConfig>(yaml).unwrap_err().to_string();
        assert!(err.contains(needle), "{err}");
    }
    let ok_yaml = "version: 2\nprojects:\n  jobs:\n    root: services\n    queues:\n      waitScopes: [\"workers/**\", \"services/already/**\", \"services\"]\n  web:\n    root: apps/web\nqueues:\n  factories:\n    enqueue:\n      - { callee: enqueueJob, queue: 0, job: 1, options: 3 }\n";
    let config: NoMistakesConfig = serde_yaml::from_str(ok_yaml).unwrap();
    let roles = config.queue_factory_roles();
    let jobs = roles
        .wait_scopes
        .iter()
        .find(|p| p.root == "services")
        .unwrap();
    assert_eq!(
        jobs.scopes,
        ["services", "services/already/**", "services/workers/**"]
    );
    assert!(roles
        .wait_scopes
        .iter()
        .find(|p| p.root == "apps/web")
        .unwrap()
        .scopes
        .is_empty());
    let mut bad_enqueue = roles.clone();
    bad_enqueue.enqueue[0].job = crate::config::v2::schema::EnqueueSelector::Positional(9);
    assert!(roles.clone().merge(&bad_enqueue).is_err());
}

#[test]
fn queue_policy_configs_round_trip_and_validate() {
    let req_cfg: NoMistakesConfig = serde_yaml::from_str(
        "version: 2\nqueues:\n  requiredJobOptions: [attempts]\n  requiredJobOptionsByQueue:\n    items: [priority]\n    orders: []\n",
    )
    .unwrap();
    let req_ser = serde_yaml::to_string(&req_cfg).unwrap();
    assert!(req_ser.contains("requiredJobOptions") && req_ser.contains("orders: []"));
    assert!(!serde_yaml::to_string(&NoMistakesConfig::default())
        .unwrap()
        .contains("requiredJobOptions"));

    let ret_on: NoMistakesConfig =
        serde_yaml::from_str("version: 2\nqueues:\n  unboundedJobRetention: true\n").unwrap();
    assert_eq!(
        ret_on.queues.unbounded_job_retention,
        Some(UnboundedJobRetentionConfig::all())
    );
    assert!(serde_yaml::from_str::<NoMistakesConfig>(
        "version: 2\nqueues:\n  unboundedJobRetention:\n    require: [bogus]\n",
    )
    .is_err());
    assert!(UnboundedJobRetentionConfig {
        require: Vec::new(),
        allow_paths: vec!["[unclosed".to_string()],
    }
    .allow_globset()
    .is_some());

    let state_on: NoMistakesConfig =
        serde_yaml::from_str("version: 2\nqueues:\n  jobStateAsRecord: true\n").unwrap();
    assert_eq!(
        state_on.queues.job_state_as_record,
        Some(JobStateAsRecordConfig::default())
    );
    let state_custom: NoMistakesConfig = serde_yaml::from_str(
        "version: 2\nqueues:\n  jobStateAsRecord:\n    allowPaths: ['./apps/admin/**']\n",
    )
    .unwrap();
    assert!(state_custom
        .queues
        .job_state_as_record
        .as_ref()
        .unwrap()
        .allow_globset()
        .is_some_and(|set| set.is_match("apps/admin/view.ts")));
    assert!(serde_yaml::from_str::<NoMistakesConfig>(
        "version: 2\nqueues:\n  jobStateAsRecord:\n    allowPaths: ['[unclosed']\n",
    )
    .is_err());

    let inc_paths: NoMistakesConfig = serde_yaml::from_str(
        "version: 2\nqueues:\n  includeTests: ['tests/orders.test.ts', 'tests/orders.test.ts']\n",
    )
    .unwrap();
    assert_eq!(
        inc_paths.queues.include_tests,
        Some(QueueIncludeTestsConfig::Paths(vec![
            "tests/orders.test.ts".to_string()
        ]))
    );
    assert_eq!(JobRetentionKey::RemoveOnFail, JobRetentionKey::RemoveOnFail);
}

#[test]
fn scheduler_and_enqueue_wrapper_configs_round_trip_and_reject_conflicts() {
    let sched_root = fixture("job-scheduler-template");
    let sched_cfg = load_v2_config(&sched_root, None).unwrap();
    let json = serde_json::to_value(&sched_cfg).unwrap();
    let decoded: NoMistakesConfig = serde_json::from_value(json).unwrap();
    assert_eq!(
        decoded.queues.factories.job_scheduler,
        sched_cfg.queues.factories.job_scheduler
    );
    assert!(load_v2_config(&sched_root, Some(&sched_root.join("conflict.yml"))).is_err());
    let left = load_v2_config(&sched_root, Some(&sched_root.join("merge-a.yml"))).unwrap();
    let right = load_v2_config(&sched_root, Some(&sched_root.join("merge-b.yml"))).unwrap();
    assert!(left
        .queues
        .factories
        .clone()
        .merge(&right.queues.factories)
        .is_err());

    let wrap_root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/queue-wrapper-unit-3904");
    let input = std::fs::read_to_string(wrap_root.join(".no-mistakes.yml")).unwrap();
    let yaml: serde_yaml::Value = serde_yaml::from_str(&input).unwrap();
    let serialized =
        serde_yaml::to_value(serde_yaml::from_str::<NoMistakesConfig>(&input).unwrap()).unwrap();
    let sort_roles = |v: &serde_yaml::Value| {
        let mut r = v["queues"]["factories"]["enqueue"]
            .as_sequence()
            .unwrap()
            .clone();
        r.sort_by_key(|item| item["callee"].as_str().unwrap().to_owned());
        r
    };
    assert_eq!(sort_roles(&serialized), sort_roles(&yaml));
    for name in ["both-queue-targets", "neither-queue-target"] {
        let bad =
            std::fs::read_to_string(wrap_root.join("configs").join(format!("{name}.yml"))).unwrap();
        assert!(
            serde_yaml::from_str::<NoMistakesConfig>(&bad).is_err(),
            "{name}"
        );
    }
    for field in ["queue", "job", "defaults", "options"] {
        let bad = std::fs::read_to_string(
            wrap_root
                .join("configs")
                .join(format!("unknown-{field}-selector-key.yml")),
        )
        .unwrap();
        assert!(
            serde_yaml::from_str::<NoMistakesConfig>(&bad).is_err(),
            "{field}"
        );
    }
}

#[test]
fn wait_forms_wait_scopes_and_shared_test_scope_preserve_v2_semantics() {
    let wf_root = fixture("wait-forms");
    let wf_cfg = load_v2_config(&wf_root, None).unwrap();
    let other = load_v2_config(&wf_root, Some(&wf_root.join("merge.yml"))).unwrap();
    let mut wf_roles = wf_cfg.queues.factories.clone();
    wf_roles.merge(&other.queues.factories).unwrap();
    assert_eq!(
        wf_roles.enqueue_and_wait,
        ["awaitResult", "submitForResult"]
    );
    let files = crate::codebase::ts_source::discover_files(&wf_root, &[]);
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let mut plan = crate::codebase::check_facts::CheckFactPlan {
        queue: true,
        queue_factory_roles: wf_cfg.queue_factory_roles(),
        ..Default::default()
    };
    crate::codebase::check_facts::configure_family_path_scopes(
        &wf_root, &files, &wf_cfg, &sources, &mut plan,
    )
    .unwrap();
    let crate::codebase::check_facts::FamilyPathScope::Only(paths) = plan.queue_paths else {
        panic!("wait candidates unexpectedly widened");
    };
    assert!(
        paths.contains(&crate::codebase::ts_resolver::normalize_path(
            &wf_root.join("api/routes/escaped.ts")
        ))
    );
    assert!(
        !paths.contains(&crate::codebase::ts_resolver::normalize_path(
            &wf_root.join("api/unrelated-escape.ts")
        ))
    );

    let workspace_root = fixture("wait-scopes-shared-root");
    let mut workspace_roles = load_v2_config(&workspace_root, None)
        .unwrap()
        .queue_factory_roles();
    workspace_roles
        .merge(
            &load_v2_config(&workspace_root, Some(&workspace_root.join("merge.yml")))
                .unwrap()
                .queue_factory_roles(),
        )
        .unwrap();
    assert_eq!(
        workspace_roles.wait_scopes,
        vec![
            ProjectWaitScopes {
                root: "api".into(),
                scopes: vec![
                    "api/admin/**".into(),
                    "api/extra/**".into(),
                    "api/routes/**".into()
                ]
            },
            ProjectWaitScopes {
                root: "workers".into(),
                scopes: vec!["workers/tasks/**".into()]
            },
        ]
    );
    let unrestricted = load_v2_config(
        &workspace_root,
        Some(&workspace_root.join("unrestricted-first.yml")),
    )
    .unwrap()
    .queue_factory_roles();
    let expected = vec![ProjectWaitScopes {
        root: "api".into(),
        scopes: vec![],
    }];
    assert_eq!(unrestricted.wait_scopes, expected);
    let mut narrow = load_v2_config(&workspace_root, None)
        .unwrap()
        .queue_factory_roles();
    narrow.merge(&unrestricted).unwrap();
    assert_eq!(narrow.wait_scopes, expected);
    let _check_roles_type: QueueFactoryRoles = narrow;

    let st_root = fixture("shared-test-scope-all-rules");
    let default_report = analyze_project(&st_root, None, &[]).unwrap();
    assert!(default_report
        .check
        .iter()
        .all(|f| f.file != "tests/all-rules.test.ts"));
    let included =
        analyze_project_with_config(&st_root, None, Some(&st_root.join("include-all.yml")), &[])
            .unwrap();
    let test_kinds: std::collections::BTreeSet<&str> = included
        .check
        .iter()
        .filter(|f| f.file == "tests/all-rules.test.ts")
        .map(|f| f.kind.as_str())
        .collect();
    for expected_kind in [
        "invalid-job-id",
        "job-state-as-record",
        "missing-job-option",
        "mixed-priority",
        "queue-cycle",
        "self-dedup-enqueue",
        "shared-queue-rate-limit",
        "unbounded-job-retention",
        "worker-rate-limit-per-process",
    ] {
        assert!(
            test_kinds.contains(expected_kind),
            "{expected_kind}: {test_kinds:?}"
        );
    }
}

#[test]
fn discover_source_files_lists_ts_files_without_yaml() {
    let root = fixture("basic").canonicalize().unwrap();
    let mut names: Vec<String> = discover_source_files(&root)
        .into_iter()
        .map(|path| relative_string(&root, &path))
        .collect();
    names.sort();
    assert_eq!(names, ["enqueue.ts", "queues.ts", "worker.ts"]);
}
