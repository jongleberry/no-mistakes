//! Ordinary imported SQL fragment forms that used to fall out of the walk.

use super::super::check_json_snapshot::rules_path;
use no_mistakes::postgres_lock_inventory::{run, PostgresLockInventoryOptions};
use std::collections::BTreeSet;
use std::path::Path;

type Marks = BTreeSet<(String, usize)>;

fn marked(root: &Path, file: &str, mark: &str) -> Marks {
    std::fs::read_to_string(root.join(file))
        .unwrap()
        .lines()
        .enumerate()
        .filter(|(_, line)| line.trim_end().ends_with(mark))
        .map(|(index, _)| (file.to_string(), index + 1))
        .collect()
}

fn lines(entries: impl IntoIterator<Item = (String, usize)>) -> Marks {
    entries.into_iter().collect()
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
        marked(&root, "src/uses.mts", "// LOCK")
    );
    assert_eq!(
        lines(
            report
                .unanalyzed
                .iter()
                .map(|gap| (gap.file.clone(), gap.line))
        ),
        marked(&root, "src/uses.mts", "// GAP")
    );
}
