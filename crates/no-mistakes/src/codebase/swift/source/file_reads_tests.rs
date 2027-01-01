use super::extract_swift_file_reads;
use crate::codebase::swift::source::parse_tree;
use std::path::PathBuf;

fn fixture_source(rel: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-source-readers")
        .join(rel);
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn extracts_swift_reader_helpers_and_ignores_plain_mentions() {
    let source = fixture_source("packages/ui/Tests/UITests/RoutingSourceTests.swift");
    let tree = parse_tree(&source);
    let facts = extract_swift_file_reads(&tree, &source);

    let repo_source = facts
        .helpers
        .iter()
        .find(|h| h.name == "repoSource")
        .expect("repoSource helper");
    assert!(repo_source.is_reader, "{repo_source:#?}");
    assert!(repo_source.template.is_some(), "{repo_source:#?}");

    let local_source = facts
        .helpers
        .iter()
        .find(|h| h.name == "localSource")
        .expect("localSource helper");
    assert!(local_source.is_reader, "{local_source:#?}");
    assert_eq!(
        local_source
            .template
            .as_ref()
            .and_then(|t| t.substitute(&[Some(vec!["Banner.swift".to_string()])])),
        Some(
            ["packages", "ui", "Sources", "UI", "Banner.swift"]
                .into_iter()
                .map(str::to_string)
                .collect()
        ),
        "{local_source:#?}"
    );
    assert!(
        facts.helper_calls.iter().any(|c| {
            c.name == "repoSource"
                && c.args == vec![Some(vec!["apps/shell/Routing.swift".to_string()])]
        }),
        "{facts:#?}"
    );
    assert!(
        facts.helper_calls.iter().any(|c| {
            c.name == "localSource" && c.args == vec![Some(vec!["Banner.swift".to_string()])]
        }),
        "{facts:#?}"
    );

    let other = fixture_source("packages/ui/Tests/UITests/OtherSourceTests.swift");
    let other_facts = extract_swift_file_reads(&parse_tree(&other), &other);
    assert_eq!(
        other_facts.direct_paths,
        vec![vec!["apps", "shell", "OtherShell.swift"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()],
        "{other_facts:#?}"
    );

    let noise = fixture_source("packages/other/Tests/OtherTests/NoiseTests.swift");
    let noise_facts = extract_swift_file_reads(&parse_tree(&noise), &noise);
    assert!(noise_facts.direct_paths.is_empty(), "{noise_facts:#?}");
    assert!(noise_facts.helpers.is_empty(), "{noise_facts:#?}");
}
