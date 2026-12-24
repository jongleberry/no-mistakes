use super::{may_name, normalize_identifier, normalize_table_name};

#[test]
fn quoted_identifier_fixtures_preserve_case_and_component_boundaries() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/catalog/identifier-names.json");
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for case in cases {
        let input = case["input"].as_str().unwrap();
        assert_eq!(normalize_table_name(input), case["table"].as_str().unwrap());
        assert_eq!(
            normalize_identifier(input),
            case["identifier"].as_str().unwrap()
        );
    }
}

#[test]
fn template_names_mean_any_text_in_their_place() {
    for (written, name, expected) in [
        ("votes_idx", "votes_idx", true),
        ("Votes_Idx", "votes_idx", true),
        ("votes_idx", "votes_idx_2", false),
        ("dynamic_identifier", "votes_idx", true),
        ("dynamic_value", "votes_idx", true),
        ("votes_dynamic_value", "votes_idx", true),
        ("votes_dynamic_value", "likes_idx", false),
        ("dynamic_value_idx", "votes_idx", true),
        ("dynamic_value_idx", "votes_key", false),
        ("a_dynamic_value_b_dynamic_value_c", "a_1_b_2_c", true),
        ("a_dynamic_value_b_dynamic_value_c", "a_1_2_c", false),
        ("ab_dynamic_value_b", "ab_b", false),
    ] {
        assert_eq!(may_name(written, name), expected, "{written} for {name}");
    }
}
