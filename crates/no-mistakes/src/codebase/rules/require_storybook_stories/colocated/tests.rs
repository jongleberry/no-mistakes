use super::covered_components;
use super::super::tests::fixture;
use super::super::types::Component;
use crate::codebase::check_facts::CheckFactMap;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[test]
fn covered_components_accepts_only_direct_colocated_test_and_mock_suffixes() {
    let root = fixture("colocated-tests");
    let files = crate::codebase::ts_source::discover_files(&root, &[]);
    let shared = CheckFactMap {
        files,
        ..Default::default()
    };
    let mut components = ["PlainTsx", "MockTsx", "PlainTs", "MockTs", "SpecOnly", "NestedOnly"]
        .into_iter()
        .map(|name| {
            let rel = format!("components/{name}.tsx");
            Component {
                key: format!("{rel}#{name}"),
                file: root.join(&rel),
                repo_file: rel.clone(),
                project_file: rel,
                export_name: name.to_string(),
                line: 1,
                explicit: true,
            }
        })
        .collect::<Vec<_>>();
    components.push(Component {
        key: "#EmptyPath".to_string(),
        file: PathBuf::new(),
        repo_file: String::new(),
        project_file: String::new(),
        export_name: "EmptyPath".to_string(),
        line: 1,
        explicit: true,
    });

    let covered = covered_components(&shared, &components);

    assert_eq!(
        covered,
        BTreeSet::from([
            "components/MockTs.tsx#MockTs".to_string(),
            "components/MockTsx.tsx#MockTsx".to_string(),
            "components/PlainTs.tsx#PlainTs".to_string(),
            "components/PlainTsx.tsx#PlainTsx".to_string(),
        ])
    );
}
