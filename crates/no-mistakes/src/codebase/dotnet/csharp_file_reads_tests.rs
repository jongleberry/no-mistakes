use super::{extract_csharp_file_reads, DelegateArg, HelperDelegate};
use crate::codebase::dotnet::csharp_declarations::parse_csharp_tree;
use std::path::PathBuf;

fn single_literal(call: &HelperDelegate) -> Option<Vec<String>> {
    let [(None, Some(DelegateArg::Template(template)))] = &call.args[..] else {
        return None;
    };
    template.as_literals()
}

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
            c.call.name == "ReadPage"
                && single_literal(&c.call) == Some(vec!["BannerPage.xaml".to_string()])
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

#[test]
fn handles_quote_free_helpers_interpolation_inline_data_locals_and_local_calls() {
    let quote_free = "class Reader { static string Read(string path) => File.ReadAllText(path); }";
    let qf_facts = extract_csharp_file_reads(&parse_csharp_tree(quote_free), quote_free);
    assert!(
        qf_facts
            .helpers
            .iter()
            .any(|h| h.name == "Read" && h.is_reader && h.template.is_some()),
        "{qf_facts:#?}"
    );

    let interp = r#"
class Tests {
    void Check() {
        var name = "BannerPage";
        File.ReadAllText($"App/Pages/{name}.xaml");
    }
}"#;
    let interp_facts = extract_csharp_file_reads(&parse_csharp_tree(interp), interp);
    assert_eq!(
        interp_facts.direct_paths,
        vec![vec!["App/Pages/BannerPage.xaml".to_string()]],
        "{interp_facts:#?}"
    );

    let inline_local = r#"
class Tests {
    [InlineData("BannerPage.xaml")]
    void Check(string page) {
        var path = Path.Combine("App", "Pages", page);
        File.ReadAllText(path);
    }
}"#;
    let il_facts = extract_csharp_file_reads(&parse_csharp_tree(inline_local), inline_local);
    assert_eq!(
        il_facts.direct_paths,
        vec![vec![
            "App".to_string(),
            "Pages".to_string(),
            "BannerPage.xaml".to_string(),
        ]],
        "{il_facts:#?}"
    );

    let local_call = r#"
class Tests {
    static string Locate(string name) => Path.Combine("App", "Pages", name);
    void Check() {
        var path = Locate("BannerPage.xaml");
        File.ReadAllText(path);
    }
}"#;
    let lc_facts = extract_csharp_file_reads(&parse_csharp_tree(local_call), local_call);
    assert!(
        lc_facts.helper_calls.iter().any(|c| {
            c.call.name == "Locate"
                && c.inside_sink
                && single_literal(&c.call) == Some(vec!["BannerPage.xaml".to_string()])
        }),
        "{lc_facts:#?}"
    );
}
