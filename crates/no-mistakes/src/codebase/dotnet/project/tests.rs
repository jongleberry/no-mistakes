use super::parse_msbuild_json;
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn msbuild_json_parser_collects_build_input_items() {
    let project_path = Path::new("/repo/src/App/App.csproj");
    let json = r#"{
      "Properties": {},
      "Items": {
        "AdditionalFiles": [{ "Identity": "messages.txt" }],
        "Page": [{ "Identity": "Views/Greeting.xaml" }],
        "ApplicationDefinition": [{ "Identity": "App.xaml" }],
        "MauiXaml": [{ "Identity": "Views/Handwritten.xaml" }]
      }
    }"#;
    let facts = parse_msbuild_json(&project_path, json).expect("json should parse");
    let names: BTreeSet<String> = facts
        .build_inputs
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();

    assert_eq!(
        names,
        BTreeSet::from([
            "App.xaml".to_string(),
            "Greeting.xaml".to_string(),
            "Handwritten.xaml".to_string(),
            "messages.txt".to_string()
        ])
    );
}
