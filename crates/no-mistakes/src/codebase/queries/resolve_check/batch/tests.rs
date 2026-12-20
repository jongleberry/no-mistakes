use super::target_imports;
use crate::codebase::queries::shared::resolve_targets;
use crate::codebase::ts_source::facts::{TsFactMap, TsFileFacts};
use std::path::PathBuf;

fn target() -> crate::codebase::queries::shared::Target {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/queries/fixture");
    resolve_targets(&[PathBuf::from("consumer.ts")], Some(&root), None)
        .unwrap()
        .remove(0)
}

#[test]
fn target_imports_propagates_prepared_fact_failures() {
    let target = target();
    let read_error = TsFactMap::from([(
        target.abs_file.clone(),
        TsFileFacts {
            operational_error: Some("failed to read consumer.ts: invalid UTF-8".to_string()),
            ..TsFileFacts::default()
        },
    )]);
    assert!(target_imports(&target, &read_error)
        .unwrap_err()
        .to_string()
        .contains("failed to read"));

    let fatal_parse = TsFactMap::from([(
        target.abs_file.clone(),
        TsFileFacts {
            parse_error: Some("parser panicked".to_string()),
            fatal_parse_error: true,
            ..TsFileFacts::default()
        },
    )]);
    assert!(target_imports(&target, &fatal_parse)
        .unwrap_err()
        .to_string()
        .contains("failed to parse"));

    let fatal_parse_without_diagnostic = TsFactMap::from([(
        target.abs_file.clone(),
        TsFileFacts {
            fatal_parse_error: true,
            ..TsFileFacts::default()
        },
    )]);
    assert!(target_imports(&target, &fatal_parse_without_diagnostic)
        .unwrap_err()
        .to_string()
        .contains("parser panicked without a diagnostic"));

    let missing = TsFactMap::default();
    assert!(target_imports(&target, &missing)
        .unwrap_err()
        .to_string()
        .contains("missing facts"));
}

#[test]
fn compute_many_groups_resolvers_by_tsconfig_and_shares_prepared_visibility() {
    use super::super::ResolveCheckArgs;
    use super::compute_many;
    use crate::diagnostics::{InvocationGuard, InvocationObserver};
    use std::sync::Arc;

    let monorepo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/cross-boundary-monorepo/fixture");
    let monorepo_files = vec![
        PathBuf::from("apps/backend/api/handler.mts"),
        PathBuf::from("apps/backend/api/core-client.mts"),
        PathBuf::from("apps/backend/services/topics/get.mts"),
        PathBuf::from("apps/web/pages/index.tsx"),
        PathBuf::from("apps/web/pages/subpath.tsx"),
    ];

    let observer = InvocationObserver::new(true);
    let reports = {
        let _guard = InvocationGuard::install(Arc::clone(&observer));
        compute_many(&ResolveCheckArgs {
            files: monorepo_files.clone(),
            root: Some(monorepo.clone()),
            tsconfig: None,
            format: None,
            json: false,
        })
        .unwrap()
    };
    let work = observer.snapshot().work;
    assert_eq!(reports.len(), 5);
    assert_eq!(
        work.get("resolver.scope_cache_requests"),
        Some(&2),
        "{work:#?}"
    );
    assert_eq!(
        work.get("resolver.scope_constructions"),
        Some(&2),
        "{work:#?}"
    );
    assert_eq!(
        work.get("resolver.visible_preparation_requests"),
        Some(&1),
        "{work:#?}"
    );
    assert_eq!(
        work.get("resolver.visible_preparations"),
        Some(&1),
        "{work:#?}"
    );

    let observer = InvocationObserver::new(true);
    let reports = {
        let _guard = InvocationGuard::install(Arc::clone(&observer));
        compute_many(&ResolveCheckArgs {
            files: monorepo_files,
            root: Some(monorepo.clone()),
            tsconfig: Some(monorepo.join("tsconfig.json")),
            format: None,
            json: false,
        })
        .unwrap()
    };
    let work = observer.snapshot().work;
    assert_eq!(reports.len(), 5);
    assert_eq!(
        work.get("resolver.scope_cache_requests"),
        Some(&1),
        "{work:#?}"
    );
    assert_eq!(
        work.get("resolver.visible_preparation_requests"),
        Some(&1),
        "{work:#?}"
    );
    assert_eq!(
        work.get("resolver.visible_preparations"),
        Some(&1),
        "{work:#?}"
    );

    let no_tsconfig = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/queries/no-tsconfig-batch/fixture");
    let observer = InvocationObserver::new(true);
    let reports = {
        let _guard = InvocationGuard::install(Arc::clone(&observer));
        compute_many(&ResolveCheckArgs {
            files: vec![PathBuf::from("a.ts"), PathBuf::from("b.ts")],
            root: Some(no_tsconfig),
            tsconfig: None,
            format: None,
            json: false,
        })
        .unwrap()
    };
    let work = observer.snapshot().work;
    assert_eq!(reports.len(), 2);
    assert!(reports.iter().all(|r| r.all_resolve));
    assert_eq!(
        work.get("resolver.scope_cache_requests"),
        Some(&2),
        "{work:#?}"
    );
    assert_eq!(
        work.get("resolver.visible_preparation_requests"),
        Some(&1),
        "{work:#?}"
    );
    assert_eq!(
        work.get("resolver.visible_preparations"),
        Some(&1),
        "{work:#?}"
    );
}
