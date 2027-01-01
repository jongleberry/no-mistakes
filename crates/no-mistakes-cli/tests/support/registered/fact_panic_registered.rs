use crate::check_json_snapshot::check_json_normalize::root_variants;
use crate::check_json_snapshot::{normalize_report, source_lines};
use no_mistakes_core::check_runner::{json_value, run_all_with_options, CheckResults};
use no_mistakes_core::codebase::fact_panic::tests::with_injected_panic;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/fact-panic-isolation/fixture")
        .canonicalize()
        .unwrap()
}

fn injected<T>(run: impl FnOnce() -> T) -> T {
    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _serial = SERIAL.lock().unwrap_or_else(|error| error.into_inner());
    with_injected_panic(&root().join("first.ts"), || {
        with_injected_panic(&root().join("second.ts"), run)
    })
}

fn normalize(report: CheckResults) -> String {
    let root = root();
    let mut json = json_value(&report);
    source_lines::add_source_lines(&mut json, &root, root.ancestors().nth(4).unwrap());
    normalize_report(&json.to_string(), &root_variants(&root))
}

#[test]
fn fact_panic_keeps_healthy_check_findings_and_deterministic_incomplete_report() {
    injected(|| {
        let reports = [1, 2].map(|jobs| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(jobs)
                .build()
                .unwrap()
                .install(|| {
                    let report =
                        run_all_with_options(root(), None, None, false, false, Default::default())
                            .unwrap();
                    assert_eq!(
                        report
                            .incomplete
                            .iter()
                            .filter(|failure| failure.consumer == "fact-extraction")
                            .count(),
                        2
                    );
                    assert_eq!(report.rules.len(), 1);
                    assert_eq!(report.rules[0].file, PathBuf::from("healthy.ts"));
                    for failure in report
                        .incomplete
                        .iter()
                        .filter(|failure| failure.consumer == "fact-extraction")
                    {
                        assert!([root().join("first.ts"), root().join("second.ts")]
                            .contains(failure.file.as_ref().unwrap()));
                        assert!(failure.message.contains("injected fact extraction failure"));
                    }
                    normalize(report)
                })
        });
        assert_eq!(reports[0], reports[1]);
        insta::assert_snapshot!("fact_panic_check_report", reports[0]);
    });
}
