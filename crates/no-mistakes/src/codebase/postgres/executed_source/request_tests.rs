use crate::codebase::postgres::EmbeddedSqlOptions;
use std::path::PathBuf;
// Every call performs a fresh public supplied-source analysis; source bytes alone are reused.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Cold request measurement requires a monotonic clock."
)]
#[ignore = "cold public API control observation"]
fn measure_single_export_request() {
    use super::{extract_executed_postgres_sql_with_imports, ExecutedPostgresSource};
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/executed-source/export-reachability-single-export.ts");
    let sources = [ExecutedPostgresSource {
        file_name: path.to_string_lossy().into_owned(),
        source: std::fs::read_to_string(&path).unwrap(),
    }];
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    pool.install(|| {
        for block in 0..4 {
            let start = std::time::Instant::now();
            for _ in 0..100 {
                let rows =
                    extract_executed_postgres_sql_with_imports(&sources, &options, &[]).unwrap();
                assert!(std::hint::black_box(rows).is_empty());
            }
            eprintln!(
                "cold_request_block={block}, jobs=1, iterations=100, elapsed={:?}",
                start.elapsed()
            );
        }
    });
}
