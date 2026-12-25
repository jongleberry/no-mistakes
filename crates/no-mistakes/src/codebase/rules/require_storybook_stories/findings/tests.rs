use super::{namespace_import_findings, stale_or_blank_allow_findings};
use super::super::tests::{empty_resolver, fixture};
use super::super::types;
use crate::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use crate::codebase::storybook::StorybookFileFacts;
use crate::codebase::ts_resolver::normalize_path;
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use std::collections::HashSet;

#[test]
fn namespace_and_allow_findings_cover_non_matching_edges() {
    let root = normalize_path(&fixture("missing"));
    let project_root = root.as_path();
    let story = normalize_path(&root.join("stories/card.stories.tsx"));
    let resolver = empty_resolver(&root);
    let mut shared = CheckFactMap {
        files: vec![root.join("components/Card.tsx")],
        ts: crate::codebase::ts_source::FileIdMap::from([(
            story.clone(),
            CheckFileFacts {
                storybook: Some(StorybookFileFacts {
                    used_runtime_imports: vec![
                        crate::codebase::storybook::UsedRuntimeImport {
                            source: "../../Outside".to_string(),
                            imported: "*".to_string(),
                            local: "Outside".to_string(),
                            namespace: true,
                            line: 7,
                        },
                        crate::codebase::storybook::UsedRuntimeImport {
                            source: "./missing".to_string(),
                            imported: "*".to_string(),
                            local: "MissingNamespace".to_string(),
                            namespace: true,
                            line: 9,
                        },
                        crate::codebase::storybook::UsedRuntimeImport {
                            source: "../components/Card".to_string(),
                            imported: "*".to_string(),
                            local: "Cards".to_string(),
                            namespace: true,
                            line: 8,
                        },
                    ],
                    side_effect_imports: vec![],
                    ..Default::default()
                }),
                ..Default::default()
            }
            .into(),
        )])
        .into_iter()
        .collect(),
        ..Default::default()
    };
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
