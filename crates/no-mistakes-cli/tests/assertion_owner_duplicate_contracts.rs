use super::*;

#[test]
fn duplicate_contracts_check_json_snapshot() {
    let root = forwarded_fixture();
    let failure = root.with_file_name("source-failure");
    crate::check_json_snapshot::assert_saved_fixture_checked(
        "coverage_producer_assertion_owner_duplicate_contracts",
        &[
            (
                "duplicate-contracts",
                root.clone(),
                root.join("jobs-duplicate-contracts.yml"),
            ),
            (
                "siblings",
                root.clone(),
                root.join("jobs-duplicate-contracts-siblings.yml"),
            ),
            (
                "dropped-alternative",
                root.clone(),
                root.join("jobs-duplicate-contracts-dropped-alternative.yml"),
            ),
            (
                "direct-source-failure",
                failure.clone(),
                failure.join("duplicate-contract-source-failure.yml"),
            ),
            (
                "table-source-failure",
                failure.clone(),
                failure.join("duplicate-contract-table-source-failure.yml"),
            ),
        ],
        &[],
        false,
        &[],
        &mut |document| {
            let duplicate_rules = document["duplicate-contracts"]["report"]["rules"]
                .as_array()
                .unwrap();
            assert_eq!(duplicate_rules.len(), 1, "{document}");
            assert_eq!(duplicate_rules[0]["target"], "incompleteTable");
            let duplicate_advisories = document["duplicate-contracts"]["report"]["advisories"]
                .as_array()
                .unwrap();
            assert_eq!(duplicate_advisories.len(), 1, "{document}");
            assert_eq!(duplicate_advisories[0]["target"], "mixedTable");
            for case in ["direct-source-failure", "table-source-failure"] {
                let message = &mut document[case]["report"]["incomplete"][0]["message"];
                let (prefix, detail) = message.as_str().unwrap().split_once(": ").unwrap();
                assert!(!detail.is_empty());
                *message = serde_json::Value::String(prefix.to_owned());
            }
        },
    );
}
