use super::super::demand;
use super::super::tests::prepared_fixture;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::ts_resolver::{load_tsconfig, ImportResolver};
use no_mistakes_postgres_engine::query_annotation::{evaluate::File, modules::Module};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

const FIXTURE: &str = "helper-tracing-resolved-external-roots";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-require-query-annotation/fixture")
        .join(FIXTURE)
        .canonicalize()
        .unwrap()
}

#[test]
fn resolved_external_edges_keep_only_reachable_executor_roots() {
    let mut files = prepared_fixture(
        FIXTURE,
        &[
            "src/external-only",
            "src/workspace-entry",
            "src/external-then-workspace",
            "src/dynamic",
            "src/unresolved",
            "src/executor-source",
            "src/trusted-source",
            "src/type-only",
            "packages/builders/index",
            "packages/executor",
        ],
    );
    for (_, file) in &mut files {
        let postgres = file.postgres_mut();
        postgres.query_annotation.truncate(1);
        postgres.embedded_sql.truncate(1);
    }
    let root = root();
    let config = load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let resolver = ImportResolver::new(&config);
    assert_eq!(
        resolver.resolve("vendor/value", &root.join("src/external-only.mts")),
        Some(root.join("vendor/value.json")),
    );
    let collected = files
        .iter()
        .map(|(path, file)| {
            (
                path.clone(),
                File {
                    module: Arc::new(Module::new(Arc::clone(&file.ts))),
                    facts: &file.postgres().query_annotation[0].1,
                    executors: file.postgres().embedded_sql[0]
                        .1
                        .call_spans
                        .iter()
                        .copied()
                        .collect(),
                },
            )
        })
        .collect();
    let selected = demand::roots(&collected, &|specifier, from| {
        resolver.resolve(specifier, from)
    })
    .into_iter()
    .map(|path| path.strip_prefix(&root).unwrap().to_path_buf())
    .collect::<BTreeSet<_>>();
    assert_eq!(
        selected,
        BTreeSet::from([
            PathBuf::from("src/workspace-entry.mts"),
            PathBuf::from("src/external-then-workspace.mts"),
            PathBuf::from("packages/builders/index.mts"),
            PathBuf::from("packages/executor.mts"),
        ])
    );
}
