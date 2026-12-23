use no_mistakes_dynamodb_engine::evaluate::{evaluate_facts, DynamodbAccessSafetyOptions};
use no_mistakes_dynamodb_engine::extract_file_facts;
use no_mistakes_dynamodb_engine::schema::DynamoSchema;
use std::path::PathBuf;

/// Every line with a finding ends with `// report: <target>`.
fn assert_marked(file: &str) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/wrapper-callers");
    let config: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let options: DynamodbAccessSafetyOptions =
        serde_yaml::from_value(config["rules"][0]["options"].clone()).unwrap();
    let schema: DynamoSchema =
        serde_yaml::from_value(config["rules"][0]["options"]["schema"].clone()).unwrap();
    let path = root.join("src").join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_file_facts(&path, file, &source, &options.custom_wrappers).unwrap();
    let output = evaluate_facts("rule", &[facts], Some(&schema), &options).unwrap();
    let mut actual: Vec<(usize, &str)> = output
        .findings
        .iter()
        .chain(&output.unanalyzable)
        .map(|f| (f.line, f.target.as_deref().unwrap()))
        .collect();
    actual.sort_unstable();
    let expected: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter_map(|(i, line)| Some((i + 1, line.split_once("// report: ")?.1)))
        .collect();
    assert_eq!(actual, expected, "{file}");
}

#[test]
fn rust_callers_are_not_asked_for_inputs_judged_in_the_callee() {
    assert_marked("callers.rs");
}

#[test]
fn rust_callers_of_another_function_of_that_name_are_still_reported() {
    assert_marked("names.rs");
}

#[test]
fn typescript_callers_are_not_asked_for_inputs_judged_in_the_callee() {
    assert_marked("callers.ts");
}

#[test]
fn typescript_callers_of_another_value_of_that_name_are_still_reported() {
    assert_marked("names.ts");
}
