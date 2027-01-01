use super::extract_csharp_file_reads;
use crate::codebase::dotnet::csharp_declarations::parse_csharp_tree;
use std::path::PathBuf;

fn fixture_source(rel: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/dotnet-source-readers")
        .join(rel);
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn extracts_inline_data_helper_chain_and_ignores_temp_reads() {
    let source = fixture_source("Core.Tests/BannerBindingTests.cs");
    let tree = parse_csharp_tree(&source);
    let facts = extract_csharp_file_reads(&tree, &source);
    assert!(
        facts.helpers.iter().any(|h| {
            h.name == "ReadPage"
                && h.is_reader
                && h.template.as_ref().is_some_and(|t| t.parts.len() == 3)
        }),
        "{facts:#?}"
    );
    assert!(
        facts.helper_calls.iter().any(|c| {
            c.name == "ReadPage" && c.args == vec![Some(vec!["BannerPage.xaml".to_string()])]
        }),
        "{facts:#?}"
    );

    let app_source = fixture_source("App.Tests/AppSource.cs");
    let app_tree = parse_csharp_tree(&app_source);
    let app_facts = extract_csharp_file_reads(&app_tree, &app_source);
    let locate = app_facts
        .helpers
        .iter()
        .find(|h| h.name == "Locate")
        .expect("Locate helper");
    assert!(!locate.is_reader, "{locate:#?}");
    assert!(
        locate
            .template
            .as_ref()
            .is_some_and(|t| !t.parts.is_empty()),
        "{locate:#?}"
    );
    let read = app_facts
        .helpers
        .iter()
        .find(|h| h.name == "Read")
        .expect("Read helper");
    assert!(read.is_reader, "{read:#?}");
    assert!(read.template.is_some(), "{read:#?}");

    let noise = fixture_source("Unrelated.Tests/NoiseTests.cs");
    let noise_tree = parse_csharp_tree(&noise);
    let noise_facts = extract_csharp_file_reads(&noise_tree, &noise);
    assert!(noise_facts.direct_paths.is_empty(), "{noise_facts:#?}");
}
