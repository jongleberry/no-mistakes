use super::super::selection;
use super::super::tests::{empty_resolver, fixture, react_component, react_facts};
use super::super::types;
use super::{dynamic_or_mock_boundary_files, transitive_covered_components};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_symbols::{Export, ExportKind, FileSymbols};
use no_mistakes_core::react_traits::report::types::ComponentRef;
use std::collections::HashSet;

#[test]
fn selection_and_transitive_helpers_cover_skip_paths() {
    let root = normalize_path(&fixture("missing"));
    let project_root = root.as_path();
    let included = root.join("components/Included.tsx");
    let excluded = root.join("components/Excluded.tsx");
    let parsed_bad = root.join("components/Bad.tsx");
    let missing_react = root.join("components/MissingReact.tsx");
    let no_source = root.join("components/NoSource.tsx");
    let outside = root.parent().unwrap().join("External.tsx");
    let opts = types::Options {
        include_all_react_named_exports: true,
        exclude: vec!["components/Excluded.tsx".to_string()],
        required_props: vec!["data-story".to_string()],
        ..Default::default()
    };
    let include = types::GlobMatcher::new(&opts.include).unwrap();
    let exclude = types::GlobMatcher::new(&opts.exclude).unwrap();
    let mut shared = crate::test_support::check_fact_map(
        vec![
            excluded.clone(),
            parsed_bad.clone(),
            missing_react.clone(),
            no_source.clone(),
            included.clone(),
        ],
        [
            (
                outside,
                crate::test_support::file_facts(|f| {
                    f.react = Some(react_facts(vec![react_component(
                        "External",
                        "External.tsx",
                        Vec::new(),
                    )]));
                    f.source = Some("export function External() { return null }".into());
                }),
            ),
            (
                excluded,
                crate::test_support::file_facts(|f| {
                    f.react = Some(react_facts(vec![react_component(
                        "Excluded",
                        "components/Excluded.tsx",
                        Vec::new(),
                    )]));
                    f.source = Some("export function Excluded() { return null }".into());
                }),
            ),
            (
                parsed_bad,
                crate::test_support::file_facts(|f| {
                    f.parse_error = Some("bad".to_string());
                    f.source = Some("export function Bad() { return null }".into());
                }),
            ),
            (
                missing_react,
                crate::test_support::file_facts(|f| {
                    f.source = Some("export function MissingReact() { return null }".into());
                }),
            ),
            (
                no_source.clone(),
                crate::test_support::file_facts(|f| {
                    f.react = Some(react_facts(vec![react_component(
                        "NoSource",
                        "components/NoSource.tsx",
                        vec![ComponentRef {
                            name: "Leaf".to_string(),
                            file: "components/Leaf.tsx".to_string(),
                        }],
                    )]));
                    f.symbols = Some(std::sync::Arc::new(FileSymbols {
                        exports: vec![Export {
                            name: "NoSource".to_string(),
                            local: None,
                            kind: ExportKind::Function,
                            line: 3,
                            is_type_only: false,
                            is_require: false,
                        }],
                        imports: Vec::new(),
                        ..Default::default()
                    }));
                }),
            ),
            (
                included.clone(),
                crate::test_support::file_facts(|f| {
                    f.react = Some(react_facts(vec![react_component(
                        "Included",
                        "components/Included.tsx",
                        Vec::new(),
                    )]));
                    f.source = Some(
                        "export function Included() { return <div data-story=\"yes\" /> }".into(),
                    );
                    f.symbols = Some(std::sync::Arc::new(FileSymbols {
                        exports: vec![Export {
                            name: "Included".to_string(),
                            local: None,
                            kind: ExportKind::Function,
                            line: 1,
                            is_type_only: false,
                            is_require: false,
                        }],
                        imports: Vec::new(),
                        ..Default::default()
                    }));
                }),
            ),
        ],
    );
    let test_filter =
        no_mistakes_core::codebase::testing_analysis::test_filter::TestFileFilter::new(
            &root,
            &no_mistakes_core::config::v2::NoMistakesConfig::default(),
        );

    let selected = selection::selected_components(
        &root,
        project_root,
        &shared,
        selection::SelectionOptions {
            options: &opts,
            wrapped: &Default::default(),
            defer_suppression: false,
            demand: None,
        },
        &include,
        &exclude,
        &test_filter,
    )
    .0;
    assert_eq!(
        selected
            .iter()
            .map(|component| component.key.as_str())
            .collect::<Vec<_>>(),
        vec![
            "components/Included.tsx#Included",
            "components/NoSource.tsx#NoSource",
        ]
    );

    std::sync::Arc::get_mut(shared.ts.get_mut(&no_source).unwrap())
        .unwrap()
        .react = Some(react_facts(vec![react_component(
        "NoSource",
        "components/NoSource.tsx",
        Vec::new(),
    )]));
    let covered = transitive_covered_components(
        &root,
        project_root,
        &shared,
        &[
            "components/NoSource.tsx#NoSource".to_string(),
            "components/Unknown.tsx#Unknown".to_string(),
        ]
        .into_iter()
        .collect(),
        (&HashSet::new(), &HashSet::new()),
        &empty_resolver(project_root),
        None,
    );
    assert_eq!(
        covered,
        [
            "components/NoSource.tsx#NoSource".to_string(),
            "components/Unknown.tsx#Unknown".to_string(),
        ]
        .into_iter()
        .collect()
    );

    let resolver = empty_resolver(project_root);
    let same_project = root.join("components/SameProject.tsx");
    let other_project = root.parent().unwrap().join("OtherProject.tsx");
    let boundary_shared = crate::test_support::check_fact_map(
        Vec::new(),
        [
            (
                root.join("loader.ts"),
                crate::test_support::file_facts(|f| {
                    f.dynamic_imports = Some(Box::new(
                        no_mistakes_testing_engine::test_no_unmocked_dynamic_imports::dynamic_imports::TestFacts {
                            dynamic_imports: vec![
                                no_mistakes_testing_engine::test_no_unmocked_dynamic_imports::dynamic_imports::DynamicImport {
                                    offset: 0,
                                    deferred: false,
                                    specifier: Some("./components/SameProject".to_string()),
                                    line: 1,
                                },
                                no_mistakes_testing_engine::test_no_unmocked_dynamic_imports::dynamic_imports::DynamicImport {
                                    offset: 0,
                                    deferred: false,
                                    specifier: Some("./components/MissingDynamic".to_string()),
                                    line: 2,
                                },
                            ],
                            mock_specifiers: vec!["../OtherProject".to_string()],
                            ..Default::default()
                        },
                    ));
                }),
            ),
            (
                root.parent().unwrap().join("loader.ts"),
                crate::test_support::file_facts(|f| {
                    f.dynamic_imports = Some(Box::new(
                        no_mistakes_testing_engine::test_no_unmocked_dynamic_imports::dynamic_imports::TestFacts {
                            dynamic_imports: vec![
                                no_mistakes_testing_engine::test_no_unmocked_dynamic_imports::dynamic_imports::DynamicImport {
                                    offset: 0,
                                    deferred: false,
                                    specifier: Some("./OtherProject".to_string()),
                                    line: 1,
                                },
                            ],
                            mock_specifiers: Vec::new(),
                            ..Default::default()
                        },
                    ));
                }),
            ),
        ],
    );
    let boundary_files =
        dynamic_or_mock_boundary_files(project_root, &boundary_shared, &resolver, None);
    assert!(boundary_files.contains(&normalize_path(&same_project)));
    assert!(!boundary_files.contains(&normalize_path(&other_project)));
}
