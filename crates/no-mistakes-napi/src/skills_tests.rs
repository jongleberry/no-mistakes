use super::{skill_get_json_impl, skill_list_json_impl};
use serde_json::{json, Value};

fn parse(json: String) -> Value {
    serde_json::from_str(&json).unwrap()
}

#[test]
fn skill_list_matches_the_cli_json_and_rejects_unknown_options() {
    let list = parse(skill_list_json_impl(json!({})).unwrap());
    let skills = list["skills"].as_array().unwrap();
    assert!(skills.iter().any(|skill| skill["name"] == "no-mistakes"));
    assert!(skills.iter().all(|skill| skill["text"].is_null()));
    assert!(skill_list_json_impl(json!({ "unknownField": true })).is_err());
}

#[test]
fn skill_get_returns_the_document_and_names_valid_skills_for_an_unknown_name() {
    let document = parse(skill_get_json_impl(json!({ "name": "queue-rules" })).unwrap());
    assert_eq!(document["name"], "queue-rules");
    assert!(document["text"]
        .as_str()
        .unwrap()
        .starts_with("---\nname: queue-rules\n"));
    let error = skill_get_json_impl(json!({ "name": "postgres-no-offset" })).unwrap_err();
    assert!(error.reason.contains("Valid skills: "), "{}", error.reason);
    assert!(skill_get_json_impl(json!({})).is_err());
    assert!(skill_get_json_impl(json!({ "name": "queue-rules", "extra": 1 })).is_err());
}
