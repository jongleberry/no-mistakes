use super::super::tests::{empty_resolver, fixture};
use super::super::types;
use super::{namespace_import_findings, stale_or_blank_allow_findings};
use no_mistakes_core::codebase::storybook::StorybookFileFacts;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use std::collections::HashSet;

#[test]
fn namespace_and_allow_findings_cover_non_matching_edges() {
    let root = normalize_path(&fixture("missing"));
    let project_root = root.as_path();
    let story = normalize_path(&root.join("stories/card.stories.tsx"));
    let resolver = empty_resolver(&root);
    let mut shared = crate::test_support::check_fact_map(
        vec![root.join("components/Card.tsx")],
        [(
            story.clone(),
            crate::test_support::file_facts(|f| {
                f.storybook = Some(StorybookFileFacts {
                    used_runtime_imports: vec![
                        no_mistakes_core::codebase::storybook::UsedRuntimeImport {
                            source: "../../Outside".to_string(),
                            imported: "*".to_string(),
                            local: "Outside".to_string(),
                            namespace: true,
                            line: 7,
                        },
                        no_mistakes_core::codebase::storybook::UsedRuntimeImport {
                            source: "./missing".to_string(),
                            imported: "*".to_string(),
                            local: "MissingNamespace".to_string(),
                            namespace: true,
                            line: 9,
                        },
                        no_mistakes_core::codebase::storybook::UsedRuntimeImport {
                            source: "../components/Card".to_string(),
                            imported: "*".to_string(),
                            local: "Cards".to_string(),
                            namespace: true,
                            line: 8,
                        },
                    ],
                    side_effect_imports: vec![],
                    ..Default::default()
                });
            }),
        )],
    );
    let story_files = [story, root.join("stories/missing-facts.stories.tsx")]
        .into_iter()
        .collect();

    let namespace_findings =
        namespace_import_findings(&root, project_root, &shared, &story_files, &resolver);
    assert_eq!(namespace_findings.len(), 1);
    assert_eq!(namespace_findings[0].line, 8);

    let mut opts = types::Options::default();
    opts.allow_components
        .insert("components/Gone.tsx#Gone".to_string(), "gone".to_string());
    opts.allow_files.insert(
        "components/*.tsx".to_string(),
        "covered elsewhere".to_string(),
    );
    opts.allow_files.insert("blank".to_string(), "".to_string());
    let findings = stale_or_blank_allow_findings(
        &root,
        project_root,
        &opts,
        &HashSet::new(),
        (&ConfigEntries::default(), &|_| true),
        &shared,
        None,
    );
    assert!(findings.iter().any(|finding| finding
        .message
        .contains("does not match a selected component")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("must include a reason")));

    shared.files.clear();
}
