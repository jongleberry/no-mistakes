use super::*;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFileFacts, FamilyPathScope};
use crate::codebase::ts_resolver::TsConfigCatalog;

#[test]
fn missing_prepared_queue_inputs_are_failures_not_clean_negative_reports() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/basic/fixture")
        .canonicalize()
        .unwrap();
    let file = root.join("enqueue.ts");
    assert!(file.exists());
    for missing_file in [true, false] {
        let mut shared = CheckFactMap {
            files: vec![file.clone()],
            queue_paths: Some(FamilyPathScope::All),
            ..Default::default()
        };
        if !missing_file {
            shared
                .ts
                .insert(file.clone(), CheckFileFacts::default().into());
        }
        let catalog = TsConfigCatalog::forced(&root, Default::default(), None);
        let session = AnalysisSession::disabled();
        let config = NoMistakesConfig::default();
        let legacy = analyze(&root, &catalog, &config, &[], &shared, &session).unwrap_err();
        assert!(legacy.to_string().contains("missing prepared queue"));
        assert!(session.check_failures().is_empty());
        session.enable_partial_checks();
        let report = analyze(&root, &catalog, &config, &[], &shared, &session).unwrap();
        assert!(report.check.is_empty());
        let failures = session.check_failures();
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].consumer, "queues");
        assert_eq!(failures[0].file.as_ref(), Some(&file));
        assert!(failures[0].message.contains(if missing_file {
            "missing prepared queue source facts"
        } else {
            "missing prepared queue facts"
        }));
    }
}

#[test]
fn queue_resolution_reuses_the_working_file_facts() {
    use crate::codebase::check_facts::{collect_check_facts, CheckFactPlan};
    use crate::queue::resolver::{queue_import_resolver, TsConfig};

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/basic/fixture")
        .canonicalize()
        .unwrap();
    let files = crate::codebase::ts_source::discover_files(&root, &[]);
    let shared = collect_check_facts(
        &root,
        files,
        CheckFactPlan {
            queue: true,
            ..Default::default()
        },
    );
    let visible = shared.files().iter().cloned().collect();
    let config = TsConfig::default();
    let resolver = queue_import_resolver(&config, &root, &visible);
    let mut facts = queue_project_facts_from_shared(&shared, None, &root);
    let producer = root.join("enqueue.ts");
    let before = std::ptr::from_ref(&facts[&producer]);
    resolve_queue_relationships_with_resolver(
        &root,
        &mut facts,
        &resolver,
        &ConfiguredTestScope::empty(),
        |_, producers, workers, resolved| {
            assert_eq!(producers.len(), 1);
            assert_eq!(workers.len(), 1);
            assert_eq!(producers[0].queue, workers[0].queue);
            assert!(producers[0].queue.is_some());
            assert_eq!(before, std::ptr::from_ref(&resolved[&producer]));
        },
    );
}
