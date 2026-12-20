use super::check_json_case::case;
use super::check_json_snapshot::assert_saved_fixture_report;

#[test]
fn entrypoint_effect_barrier_json_matches_snapshot() {
    let fixture = |label: &'static str, name: &str| {
        case(
            label,
            &format!("test-cases/rules/entrypoint-effect-barrier/{name}"),
            ".no-mistakes.yml",
        )
    };
    let value = assert_saved_fixture_report(
        "entrypoint_effect_barrier",
        &[
            fixture("reaches", "reaches"),
            fixture("allowed", "allowed"),
            fixture("config", "config"),
            fixture("mixed", "mixed"),
            fixture("direct-helper", "direct-helper"),
            fixture("guarded-helper", "guarded-helper"),
            fixture("shared-callback", "shared-callback"),
            fixture("ordinary-callback", "ordinary-callback"),
            fixture("broken-helper", "broken-helper"),
            fixture("no-sinks", "no-sinks"),
            fixture("no-roots", "no-roots"),
        ],
        &[],
        &[],
    );
    let reaches = value["reaches"]["report"]["rules"].as_array().unwrap();
    assert_eq!(reaches.len(), 5, "{reaches:?}");
    for (file, line, handler) in [
        (
            "src/handlers/registered.mts",
            9,
            "src/handlers/registered.mts",
        ),
        (
            "src/handlers/routes.mts",
            6,
            "src/handlers/routes.mts#directHandler",
        ),
        (
            "src/handlers/routes.mts",
            10,
            "src/handlers/routes.mts#helperHandler",
        ),
        (
            "src/handlers/routes.mts",
            44,
            "src/handlers/routes.mts#ungatedCallbackHandler",
        ),
        (
            "src/handlers/routes.mts",
            47,
            "src/handlers/routes.mts#arrowHandler",
        ),
    ] {
        assert!(
            reaches.iter().any(|finding| {
                finding["file"] == file
                    && finding["line"] == line
                    && finding["message"]
                        .as_str()
                        .is_some_and(|message| message.contains(&format!("handler `{handler}`")))
            }),
            "{file}:{line} {handler} missing: {reaches:?}"
        );
    }
    assert!(reaches.iter().all(|finding| {
        !finding["message"]
            .as_str()
            .is_some_and(|message| message.contains("BarrierHandler"))
            && !finding["message"]
                .as_str()
                .is_some_and(|message| message.contains("cachedGetterHandler"))
    }));
    assert_eq!(
        value["allowed"]["report"]["rules"].as_array().unwrap(),
        &Vec::<serde_json::Value>::new()
    );
    let config = value["config"]["report"]["rules"].as_array().unwrap();
    assert_eq!(config.len(), 2, "{config:?}");
    assert!(config.iter().any(|finding| finding["message"]
        .as_str()
        .is_some_and(|message| message.contains("entrypoints pattern"))));
    assert!(config.iter().any(|finding| finding["message"]
        .as_str()
        .is_some_and(|message| message.contains("resolves to no repository callable"))));
}
