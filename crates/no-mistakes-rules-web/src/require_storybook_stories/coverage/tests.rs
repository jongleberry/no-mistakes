use super::super::tests::{empty_resolver, fixture, same_resolver};
use super::super::types;
use super::{directly_covered_components, reachable_story_files};
use no_mistakes_core::codebase::storybook::StorybookFileFacts;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_symbols::{Export, ExportKind, FileSymbols};
use std::collections::HashSet;

#[test]
fn reachable_story_files_skip_unreadable_story_facts() {
    let root = normalize_path(&fixture("missing"));
    let story = normalize_path(&root.join("stories/card.stories.tsx"));
    let stories = vec!["stories/**/*.stories.tsx".to_string()];
    let matcher = types::GlobMatcher::new(&stories).unwrap();
    let resolver = empty_resolver(&root);

    let mut parse_error_facts = crate::test_support::check_fact_map(
        vec![story.clone()],
        [(
            story.clone(),
            crate::test_support::file_facts(|f| f.parse_error = Some("bad syntax".to_string())),
        )],
    );
    let files = reachable_story_files(&root, &parse_error_facts, &matcher, &resolver, None);
    assert_eq!(files, [story.clone()].into_iter().collect());

    parse_error_facts.ts.insert(
        story.clone(),
        crate::test_support::file_facts(|f| f.storybook = None),
    );
    let files = reachable_story_files(&root, &parse_error_facts, &matcher, &resolver, None);
    assert_eq!(files, [story.clone()].into_iter().collect());

    parse_error_facts.ts = Default::default();
    let files = reachable_story_files(&root, &parse_error_facts, &matcher, &resolver, None);
    assert_eq!(files, [story].into_iter().collect());
}

#[test]
fn coverage_helpers_handle_unresolved_and_reexport_edges() {
    let root = normalize_path(&fixture("missing"));
    let story = normalize_path(&root.join("stories/card.stories.tsx"));
    let linked_story = normalize_path(&root.join("stories/linked.story.tsx"));
    let component = normalize_path(&root.join("components/Card.tsx"));
    let reexport = normalize_path(&root.join("components/index.ts"));
    let cycle = normalize_path(&root.join("components/cycle.ts"));
    let resolver = empty_resolver(&root);
    let stories = vec!["stories/card.stories.tsx".to_string()];
    let matcher = types::GlobMatcher::new(&stories).unwrap();
    let component_key = types::component_key("components/Card.tsx", "Card");
    let component_keys = HashSet::from([component_key.clone()]);
    let shared = crate::test_support::check_fact_map(
        vec![story.clone(), linked_story.clone()],
        [
            (
                story.clone(),
                crate::test_support::file_facts(|f| {
                    f.storybook = Some(StorybookFileFacts {
                        used_runtime_imports: vec![
                            no_mistakes_core::codebase::storybook::UsedRuntimeImport {
                                source: "./missing".to_string(),
                                imported: "Missing".to_string(),
                                local: "Missing".to_string(),
                                namespace: false,
                                line: 2,
                            },
                            no_mistakes_core::codebase::storybook::UsedRuntimeImport {
                                source: "../components/index".to_string(),
                                imported: "CardAlias".to_string(),
                                local: "CardAlias".to_string(),
                                namespace: false,
                                line: 3,
                            },
                            no_mistakes_core::codebase::storybook::UsedRuntimeImport {
                                source: "../components/index".to_string(),
                                imported: "CardAlias".to_string(),
                                local: "CardAliasNamespace".to_string(),
                                namespace: true,
                                line: 4,
                            },
                            no_mistakes_core::codebase::storybook::UsedRuntimeImport {
                                source: "../components/index".to_string(),
                                imported: "*".to_string(),
                                local: "Components".to_string(),
                                namespace: false,
                                line: 5,
                            },
                            no_mistakes_core::codebase::storybook::UsedRuntimeImport {
                                source: "../../Outside".to_string(),
                                imported: "Outside".to_string(),
                                local: "Outside".to_string(),
                                namespace: false,
                                line: 6,
                            },
                        ],
                        side_effect_imports: vec![
                            no_mistakes_core::codebase::storybook::StorybookSideEffectImport {
                                source: "./missing-side-effect".to_string(),
                                line: 6,
                            },
                            no_mistakes_core::codebase::storybook::StorybookSideEffectImport {
                                source: "./linked.story".to_string(),
                                line: 7,
                            },
                            no_mistakes_core::codebase::storybook::StorybookSideEffectImport {
                                source: "./card.stories".to_string(),
                                line: 8,
                            },
                        ],
                        ..Default::default()
                    });
                }),
            ),
            (
                linked_story,
                crate::test_support::file_facts(|f| {
                    f.storybook = Some(StorybookFileFacts::default());
                }),
            ),
            (
                component,
                crate::test_support::file_facts(|f| {
                    f.symbols = Some(std::sync::Arc::new(FileSymbols {
                        exports: vec![Export {
                            name: "Card".to_string(),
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
            (
                reexport.clone(),
                crate::test_support::file_facts(|f| {
                    f.symbols = Some(std::sync::Arc::new(FileSymbols {
                        exports: vec![
                            Export {
                                name: "TypeOnly".to_string(),
                                local: None,
                                kind: ExportKind::ReExport {
                                    source: "./Card".to_string(),
                                    imported: "Card".to_string(),
                                },
                                line: 1,
                                is_type_only: true,
                                is_require: false,
                            },
                            Export {
                                name: "Other".to_string(),
                                local: None,
                                kind: ExportKind::ReExport {
                                    source: "./Card".to_string(),
                                    imported: "Card".to_string(),
                                },
                                line: 2,
                                is_type_only: false,
                                is_require: false,
                            },
                            Export {
                                name: "CardAlias".to_string(),
                                local: None,
                                kind: ExportKind::ReExport {
                                    source: "./Card".to_string(),
                                    imported: "Card".to_string(),
                                },
                                line: 3,
                                is_type_only: false,
                                is_require: false,
                            },
                            Export {
                                name: "*".to_string(),
                                local: None,
                                kind: ExportKind::ReExport {
                                    source: "./Card".to_string(),
                                    imported: "*".to_string(),
                                },
                                line: 4,
                                is_type_only: false,
                                is_require: false,
                            },
                        ],
                        imports: Vec::new(),
                        ..Default::default()
                    }));
                }),
            ),
            (
                cycle.clone(),
                crate::test_support::file_facts(|f| {
                    f.symbols = Some(std::sync::Arc::new(FileSymbols {
                        exports: vec![Export {
                            name: "Cycle".to_string(),
                            local: None,
                            kind: ExportKind::ReExport {
                                source: "./cycle".to_string(),
                                imported: "Cycle".to_string(),
                            },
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

    let story_files = reachable_story_files(&root, &shared, &matcher, &resolver, None);
    assert!(story_files.contains(&story));
    assert!(story_files.iter().any(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name == "linked.story.tsx")
    }));

    let covered = directly_covered_components(
        &root,
        &shared,
        &story_files
            .iter()
            .cloned()
            .chain([root.join("stories/missing-facts.stories.tsx")])
            .collect(),
        same_resolver(&resolver),
        &component_keys,
        None,
    );
    assert_eq!(covered, [component_key].into_iter().collect());

    let cycle_story = crate::test_support::check_fact_map(
        vec![story.clone()],
        [
            (
                story.clone(),
                crate::test_support::file_facts(|f| {
                    f.storybook = Some(StorybookFileFacts {
                        used_runtime_imports: vec![
                            no_mistakes_core::codebase::storybook::UsedRuntimeImport {
                                source: "../components/cycle".to_string(),
                                imported: "Cycle".to_string(),
                                local: "Cycle".to_string(),
                                namespace: false,
                                line: 1,
                            },
                        ],
                        side_effect_imports: Vec::new(),
                        ..Default::default()
                    });
                }),
            ),
            (
                cycle,
                crate::test_support::file_facts(|f| {
                    f.symbols = Some(std::sync::Arc::new(FileSymbols {
                        exports: vec![Export {
                            name: "Cycle".to_string(),
                            local: None,
                            kind: ExportKind::ReExport {
                                source: "./cycle".to_string(),
                                imported: "Cycle".to_string(),
                            },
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
    assert!(directly_covered_components(
        &root,
        &cycle_story,
        &[story].into_iter().collect(),
        same_resolver(&resolver),
        &component_keys,
        None
    )
    .is_empty());
}
