use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const RULE: &str = "no-raw-ephemeral-port";

#[test]
fn no_raw_ephemeral_port_json_matches_snapshot() {
    let empty = rules_path(RULE, "configs", "empty.yml");
    let include_py = rules_path(RULE, "configs", "include-py.yml");
    let unavailable = rules_path("file-input-analysis", "fixture", "ports");
    assert_saved_fixture(
        "no_raw_ephemeral_port",
        &[
            (
                "python_shell_yaml",
                rules_path(RULE, "fixture", "fail-python"),
                empty.clone(),
            ),
            (
                "listen_zero",
                rules_path(RULE, "fixture", "fail-listen"),
                empty.clone(),
            ),
            (
                "bun_serve_zero",
                rules_path(RULE, "fixture", "fail-bun-serve"),
                empty.clone(),
            ),
            (
                "bun_serve_pass",
                rules_path(RULE, "fixture", "pass-bun-serve"),
                empty.clone(),
            ),
            (
                "bun_binding_fail",
                rules_path(RULE, "fixture", "fail-bun-binding"),
                empty.clone(),
            ),
            (
                "bun_binding_pass",
                rules_path(RULE, "fixture", "pass-bun-binding"),
                empty.clone(),
            ),
            (
                "options_variable_fail",
                rules_path(RULE, "fixture", "fail-options-variable"),
                empty.clone(),
            ),
            (
                "options_variable_pass",
                rules_path(RULE, "fixture", "pass-options-variable"),
                empty.clone(),
            ),
            (
                "options_updates_fail",
                rules_path(RULE, "fixture", "fail-options-updates"),
                empty.clone(),
            ),
            (
                "options_updates_pass",
                rules_path(RULE, "fixture", "pass-options-updates"),
                empty.clone(),
            ),
            ("pass", rules_path(RULE, "fixture", "pass"), empty.clone()),
            (
                "allow_binder",
                rules_path(RULE, "fixture", "allow"),
                rules_path(RULE, "configs", "allow-binder.yml"),
            ),
            (
                "allow_oauth_loopback",
                rules_path(RULE, "fixture", "allow-oauth-loopback"),
                rules_path(RULE, "configs", "allow-oauth-loopback.yml"),
            ),
            (
                "allow_oauth_loopback_counter",
                rules_path(RULE, "fixture", "allow-oauth-loopback-counter"),
                rules_path(RULE, "configs", "allow-oauth-loopback.yml"),
            ),
            (
                "custom_message",
                rules_path(RULE, "fixture", "fail-listen"),
                rules_path(RULE, "configs", "custom-message.yml"),
            ),
            (
                "include_py_on_listen",
                rules_path(RULE, "fixture", "fail-listen"),
                include_py.clone(),
            ),
            (
                "include_miss",
                rules_path(RULE, "fixture", "fail-python"),
                rules_path(RULE, "configs", "include-nope.yml"),
            ),
            (
                "disable_file",
                rules_path(RULE, "fixture", "disable"),
                empty.clone(),
            ),
            (
                "next_line_disable",
                rules_path(RULE, "fixture", "next-line-disable"),
                empty.clone(),
            ),
            (
                "same_line_bind",
                rules_path(RULE, "fixture", "same-line-bind"),
                empty.clone(),
            ),
            (
                "js_function_bind",
                rules_path(RULE, "fixture", "js-function-bind"),
                empty.clone(),
            ),
            (
                "js_bind_listen",
                rules_path(RULE, "fixture", "js-bind-listen"),
                empty.clone(),
            ),
            (
                "native",
                rules_path(RULE, "fixture", "native"),
                empty.clone(),
            ),
            (
                "native_cutoff",
                rules_path(RULE, "fixture", "native-cutoff"),
                empty.clone(),
            ),
            (
                "native_invalid",
                rules_path(RULE, "fixture", "native-invalid"),
                empty.clone(),
            ),
            (
                "literal_recall",
                rules_path(RULE, "fixture", "literal-recall"),
                empty,
            ),
            (
                "literal_recall_py",
                rules_path(RULE, "fixture", "literal-recall"),
                include_py,
            ),
            (
                "unavailable_report",
                unavailable.clone(),
                rules_path(RULE, "configs", "unavailable-report.yml"),
            ),
            (
                "unavailable_advise",
                unavailable.clone(),
                rules_path(RULE, "configs", "unavailable-advise.yml"),
            ),
            (
                "unavailable_ignore",
                unavailable,
                rules_path(RULE, "configs", "unavailable-ignore.yml"),
            ),
            (
                "literal_recall_allow_ts",
                rules_path(RULE, "fixture", "literal-recall"),
                rules_path(RULE, "configs", "allow-ts.yml"),
            ),
        ],
    );
}
