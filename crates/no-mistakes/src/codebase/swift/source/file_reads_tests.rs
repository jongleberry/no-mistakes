use super::{extract_swift_file_reads, SwiftPathHelperCall};
use crate::codebase::swift::source::parse_tree;
use std::path::PathBuf;

fn single_literal(call: &SwiftPathHelperCall) -> Option<Vec<String>> {
    let [(None, Some(template))] = &call.args[..] else {
        return None;
    };
    template.as_literals()
}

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
        facts
            .helper_calls
            .iter()
            .find(|call| call.name == "localSource")
            .and_then(|call| local_source.apply(call))
            .and_then(|t| t.segments()),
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
                && single_literal(c) == Some(vec!["apps/shell/Routing.swift".to_string()])
        }),
        "{facts:#?}"
    );
    assert!(
        facts.helper_calls.iter().any(|c| {
            c.name == "localSource" && single_literal(c) == Some(vec!["Banner.swift".to_string()])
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

#[test]
fn handles_quote_free_helpers_interpolation_and_local_helper_calls() {
    let quote_free = r#"
func read(_ path: String) throws -> String {
    return try String(contentsOfFile: path, encoding: .utf8)
}"#;
    let qf_facts = extract_swift_file_reads(&parse_tree(quote_free), quote_free);
    assert!(
        qf_facts
            .helpers
            .iter()
            .any(|h| h.name == "read" && h.is_reader && h.template.is_some()),
        "{qf_facts:#?}"
    );

    let interp = r#"
func check() throws {
    let stem = "Routing"
    _ = try String(contentsOfFile: "apps/shell/\(stem).swift", encoding: .utf8)
}"#;
    let interp_facts = extract_swift_file_reads(&parse_tree(interp), interp);
    assert_eq!(
        interp_facts.direct_paths,
        vec![vec![
            "apps".to_string(),
            "shell".to_string(),
            "Routing.swift".to_string(),
        ]],
        "{interp_facts:#?}"
    );

    let local_url = r#"
func check() throws {
    let url = repoURL("apps/shell/Routing.swift")
    _ = try String(contentsOf: url, encoding: .utf8)
}"#;
    let lu_facts = extract_swift_file_reads(&parse_tree(local_url), local_url);
    assert!(
        lu_facts.helper_calls.iter().any(|c| {
            c.name == "repoURL"
                && c.inside_sink
                && single_literal(c) == Some(vec!["apps/shell/Routing.swift".to_string()])
        }),
        "{lu_facts:#?}"
    );
}
