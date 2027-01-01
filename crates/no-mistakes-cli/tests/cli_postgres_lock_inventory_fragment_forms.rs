//! Each reachable lock contributes a site. Unproven calls contribute a gap.

use super::super::check_json_snapshot::rules_path;
use no_mistakes::postgres_lock_inventory::{run, PostgresLockInventoryOptions};
use std::path::Path;

type Marks = Vec<(String, usize)>;

fn marked(root: &Path, mark: &str) -> Marks {
    let mut expected = Vec::new();
    for file in ["src/control.mts", "src/uses.mts"] {
        let source = std::fs::read_to_string(root.join(file)).unwrap();
        for (index, line) in source.lines().enumerate() {
            let location = (file.to_string(), index + 1);
            if line.ends_with(mark) {
                expected.push(location);
            } else if mark == "// LOCK" && line.ends_with("// TWO LOCKS") {
                expected.extend([location.clone(), location]);
            }
        }
    }
    expected
}

fn lines(entries: impl IntoIterator<Item = (String, usize)>) -> Marks {
    let mut actual: Marks = entries.into_iter().collect();
    actual.sort();
    actual
}

#[test]
fn ordinary_imported_fragment_forms_are_read() {
    let root = rules_path(
        "postgres-lock-inventory",
        "fixture",
        "imported-fragment-forms",
    );
    let report = run(&PostgresLockInventoryOptions {
        root: root.clone(),
        config: Some(".no-mistakes.yml".into()),
        write_baseline: false,
    })
    .unwrap();
    assert_eq!(
        lines(
            report
                .sites
                .iter()
                .map(|site| (site.file.clone(), site.line))
        ),
        marked(&root, "// LOCK")
    );
    assert_eq!(
        lines(
            report
                .unanalyzed
                .iter()
                .map(|gap| (gap.file.clone(), gap.line))
        ),
        marked(&root, "// GAP")
    );
}

#[test]
fn returning_projection_keeps_locks_and_only_the_opaque_gap() {
    let name = "returning-projection";
    let root = rules_path("postgres-lock-inventory", "fixture", name);
    super::super::check_json_snapshot::assert_saved_fixture(
        "postgres_lock_inventory_returning_projection",
        &[(name, root.clone(), root.join(".no-mistakes.yml"))],
    );
    let report = run(&PostgresLockInventoryOptions {
        root,
        config: Some(".no-mistakes.yml".into()),
        write_baseline: false,
    })
    .unwrap();
    assert_eq!(
        report
            .unanalyzed
            .iter()
            .map(|gap| (gap.line, gap.reason.as_str()))
            .collect::<Vec<_>>(),
        [(37, "executor SQL could not be resolved")]
    );
    assert_eq!(
        lines(
            report
                .sites
                .iter()
                .map(|site| (site.file.clone(), site.line))
        ),
        [
            ("src/app.ts".to_string(), 23),
            ("src/imported.ts".to_string(), 16)
        ]
    );
}

#[test]
fn returning_projection_preserves_executor_reuse_and_program_arguments() {
    let root = rules_path(
        "postgres-lock-inventory",
        "fixture",
        "returning-projection-controls",
    );
    let report = run(&PostgresLockInventoryOptions {
        root,
        config: Some(".no-mistakes.yml".into()),
        write_baseline: false,
    })
    .unwrap();
    assert!(report.unanalyzed.is_empty(), "{:?}", report.unanalyzed);
    assert_eq!(
        report
            .sites
            .iter()
            .map(|site| site.line)
            .collect::<Vec<_>>(),
        [10, 10, 14]
    );
}
