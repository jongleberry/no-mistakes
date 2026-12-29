use super::{assert_saved_fixture, rules_path};
use std::{collections::BTreeSet, path::PathBuf};

// These directives contribute advisories even when the rule selects another
// file. Keep them in every case so the complete reports remain under test.
const DIRECTIVES: [&str; 8] = [
    "catalog-resolution/sql/view-suppression.sql",
    "sql/pin-query-read-preservation.sql",
    "sql/rejecting-having-projection.sql",
    "sql/suppress-file.sql",
    "sql/suppress.sql",
    "sql/wrapped-statement-suppression.sql",
    "src/statement-suppressions.mts",
    "src/wrapped-statement-suppression.mts",
];

pub(crate) fn assert_bounded_snapshot(name: &str, cases: &[(&str, PathBuf, PathBuf)]) {
    let shared = rules_path("postgres-bounded-statements", "fixture", "");
    let mut roots = Vec::new();
    let mut selected = cases.to_vec();
    for (_, root, config) in &mut selected {
        if *root != shared {
            continue;
        }
        // The shared-root rows use literal file names, including the catalog.
        // A glob or missing input should fail here instead of dropping coverage.
        let yaml: serde_yaml::Value =
            serde_yaml::from_slice(&std::fs::read(config).unwrap()).unwrap();
        let options = &yaml["rules"][0]["options"];
        let mut files = BTreeSet::from(DIRECTIVES);
        files.insert(options["schemaCatalogPath"].as_str().unwrap());
        for key in ["include", "sqlInclude"] {
            for file in options[key].as_sequence().unwrap() {
                files.insert(file.as_str().unwrap());
            }
        }
        let fixture = tempfile::tempdir().unwrap();
        for file in files {
            crate::saved_fixture::copy_file(root, fixture.path(), file.as_ref());
        }
        *root = fixture.path().to_path_buf();
        roots.push(fixture);
    }
    assert_saved_fixture(name, &selected);
}
