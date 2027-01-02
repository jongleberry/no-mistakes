use super::super::{CheckFactPlan, PathBuf};
use super::Site;
use crate::CheckFactMapPostgresExt as _;

fn fixture(name: &str) -> (PathBuf, CheckFactPlan) {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-held-client-imported-calls/fixture")
            .join(name),
    );
    let source = std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap();
    let config = serde_yaml::from_str(&source).unwrap();
    let mut plan = CheckFactPlan::default();
    crate::postgres::configure_prepared_postgres_plan(&root, &config, &mut plan).unwrap();
    (root, plan)
}

#[test]
fn held_client_only_reads_configured_rust_files_after_plan_merge() {
    let (root, configured) = fixture("scoped-sqlx");
    let mut plan = CheckFactPlan::default();
    plan.include(configured);
    let selected = root.join("src/selected.rs");
    let excluded = root.join("src/excluded.rs");
    let files = vec![selected.clone(), excluded.clone()];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let facts =
        no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            &root,
            files,
            Vec::new(),
            plan,
            None,
            sources.clone(),
        );
    assert_eq!(sources.physical_read_count(), 1);
    assert!(!facts.postgres().held.contains_key(&excluded));
    let sites = facts.postgres().held[&selected].as_ref().unwrap();
    let calls: Vec<_> = sites
        .iter()
        .map(|Site { line, callee, .. }| (*line, callee.as_str()))
        .collect();
    assert_eq!(
        calls,
        [(3, "acquire"), (9, "acquire"), (21, "storage::refresh")]
    );
}

#[test]
fn held_client_preserves_read_failure_after_inventory() {
    let (root, plan) = fixture("native-sqlx");
    let missing = root.join("src/disappeared.rs");
    let files = vec![root.join("src/lib.rs"), missing.clone()];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let facts =
        no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            &root,
            files,
            Vec::new(),
            plan,
            None,
            sources,
        );
    assert!(facts.postgres().held[&missing]
        .as_ref()
        .is_err_and(|error| error.contains("Could not read Rust source")));
}

#[test]
fn held_client_method_factory_and_reassignment() {
    use super::SiteKind;

    let (root, _) = fixture("scoped-sqlx");
    let source = std::fs::read_to_string(root.join("src/bindings.rs")).unwrap();
    let sites = super::collect(&syn::parse_file(&source).unwrap());
    assert_eq!(
        sites,
        [
            Site {
                line: 3,
                callee: "pool".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 20,
                callee: "acquire".into(),
                kind: SiteKind::HeldPoolQuery,
            },
        ]
    );
}

#[test]
fn held_client_rust_impl_nested_and_receiver_shapes() {
    use super::SiteKind;

    let (root, _) = fixture("rust-scopes");
    let source = std::fs::read_to_string(root.join("src/lib.rs")).unwrap();
    let sites = super::collect(&syn::parse_file(&source).unwrap());
    assert_eq!(
        sites,
        [
            Site {
                line: 11,
                callee: "acquire".into(),
                kind: SiteKind::HeldPoolQuery,
            },
            Site {
                line: 27,
                callee: "acquire".into(),
                kind: SiteKind::HeldPoolQuery,
            },
            Site {
                line: 49,
                callee: "service.pool".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 50,
                callee: "service.pool".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 54,
                callee: "service.pool()".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 55,
                callee: "service.pool()".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 82,
                callee: "open()".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 83,
                callee: "open()".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 108,
                callee: "Self::acquires".into(),
                kind: SiteKind::HeldPoolQuery,
            },
            Site {
                line: 109,
                callee: "Worker::acquires".into(),
                kind: SiteKind::HeldPoolQuery,
            },
            Site {
                line: 118,
                callee: "acquire".into(),
                kind: SiteKind::HeldPoolQuery,
            },
            Site {
                line: 134,
                callee: "acquire".into(),
                kind: SiteKind::HeldPoolQuery,
            },
            Site {
                line: 154,
                callee: "open()".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 155,
                callee: "open()".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 163,
                callee: "pool".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 164,
                callee: "pool".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 200,
                callee: "self.pool".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 201,
                callee: "self.pool".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 205,
                callee: "self.pool()".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 206,
                callee: "self.pool()".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 227,
                callee: "Worker::collision_positive".into(),
                kind: SiteKind::HeldPoolQuery,
            },
            Site {
                line: 261,
                callee: "Self::acquires".into(),
                kind: SiteKind::HeldPoolQuery,
            },
            Site {
                line: 262,
                callee: "LifetimeWorker::acquires".into(),
                kind: SiteKind::HeldPoolQuery,
            },
            Site {
                line: 308,
                callee: "acquire".into(),
                kind: SiteKind::HeldPoolQuery,
            },
            Site {
                line: 325,
                callee: "pool".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 326,
                callee: "pool".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 346,
                callee: "pool".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 347,
                callee: "pool".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 370,
                callee: "self.permits".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 371,
                callee: "self.permits".into(),
                kind: SiteKind::UnresolvedPool,
            },
            Site {
                line: 397,
                callee: "acquire".into(),
                kind: SiteKind::HeldPoolQuery,
            },
        ]
    );
}
