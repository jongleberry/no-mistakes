use super::check_json_case::case;
use super::check_json_snapshot::assert_saved_fixture_report;

#[test]
fn server_route_client_boundary_unresolved_policies_respect_suppression_and_exit() {
    let base = "test-cases/rules/server-route-client-boundary/unresolved-policy";
    let specs: &[(&'static str, &str, &str, &str)] = &[
        (
            "client_error",
            "client",
            "error",
            "unresolved C# HTTP client",
        ),
        (
            "client_advise",
            "client",
            "advise",
            "unresolved C# HTTP client",
        ),
        (
            "client_ignore",
            "client",
            "ignore",
            "unresolved C# HTTP client",
        ),
        (
            "client_disable_line",
            "client",
            "disable-line",
            "unresolved C# HTTP client",
        ),
        (
            "client_disable_file",
            "client",
            "disable-file",
            "unresolved C# HTTP client",
        ),
        (
            "route_error",
            "route",
            "error",
            "unresolved C# route receiver",
        ),
        (
            "route_advise",
            "route",
            "advise",
            "unresolved C# route receiver",
        ),
        (
            "route_ignore",
            "route",
            "ignore",
            "unresolved C# route receiver",
        ),
        (
            "route_disable_line",
            "route",
            "disable-line",
            "unresolved C# route receiver",
        ),
        (
            "route_disable_file",
            "route",
            "disable-file",
            "unresolved C# route receiver",
        ),
        (
            "attribute_error",
            "attribute",
            "error",
            "unresolved C# route attribute",
        ),
        (
            "attribute_advise",
            "attribute",
            "advise",
            "unresolved C# route attribute",
        ),
        (
            "attribute_ignore",
            "attribute",
            "ignore",
            "unresolved C# route attribute",
        ),
        (
            "attribute_disable_line",
            "attribute",
            "disable-line",
            "unresolved C# route attribute",
        ),
        (
            "attribute_disable_file",
            "attribute",
            "disable-file",
            "unresolved C# route attribute",
        ),
        (
            "possible_error",
            "possible",
            "error",
            "in a possible route folder",
        ),
        (
            "possible_advise",
            "possible",
            "advise",
            "in a possible route folder",
        ),
        (
            "possible_ignore",
            "possible",
            "ignore",
            "in a possible route folder",
        ),
        (
            "possible_disable_line",
            "possible",
            "disable-line",
            "in a possible route folder",
        ),
        (
            "possible_disable_file",
            "possible",
            "disable-file",
            "in a possible route folder",
        ),
    ];
    let cases: Vec<_> = specs
        .iter()
        .map(|(label, category, mode, _)| {
            case(
                label,
                &format!("{base}/{category}"),
                &format!("../{mode}.yml"),
            )
        })
        .collect();
    let reports = assert_saved_fixture_report(
        "server_route_client_boundary_unresolved_policy",
        &cases,
        &[("PATH", "")],
        &[],
    );
    for &(key, _, mode, needle) in specs {
        let entry = &reports[key];
        assert!(
            entry["report"]
                .get("incomplete")
                .and_then(|v| v.as_array())
                .is_none_or(Vec::is_empty),
            "{key}: parsed unresolved diagnostic must not produce incomplete entries: {entry}"
        );
        let rules = entry["report"]["rules"].as_array().unwrap();
        let advisories: Vec<_> = entry["report"]["advisories"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["rule"].as_str() == Some("server-route-client-boundary"))
            .collect();
        match mode {
            "error" => {
                assert_eq!(entry["exitCode"].as_i64(), Some(1), "{key}: {entry}");
                assert_eq!(rules.len(), 1, "{key}: {rules:?}");
                assert!(
                    rules[0]["message"].as_str().unwrap().contains(needle),
                    "{key}: {rules:?}"
                );
                assert!(advisories.is_empty(), "{key}: {advisories:?}");
            }
            "advise" => {
                assert_eq!(entry["exitCode"].as_i64(), Some(0), "{key}: {entry}");
                assert!(rules.is_empty(), "{key}: {rules:?}");
                assert_eq!(advisories.len(), 1, "{key}: {advisories:?}");
                assert!(
                    advisories[0]["message"].as_str().unwrap().contains(needle),
                    "{key}: {advisories:?}"
                );
            }
            "ignore" | "disable-line" | "disable-file" => {
                assert_eq!(entry["exitCode"].as_i64(), Some(0), "{key}: {entry}");
                assert!(rules.is_empty(), "{key}: {rules:?}");
                assert!(advisories.is_empty(), "{key}: {advisories:?}");
            }
            _ => unreachable!(),
        }
    }
}
