//! YAML and reporting helpers for `gh_api_shell::workflow`.

use super::workflow::WorkflowScan;
use super::{find_gh_api_line, unanalyzable_finding};
use serde_yaml::{Mapping, Value};

pub(super) struct RunDefaults<'a> {
    pub(super) shell: Option<&'a str>,
    pub(super) workdir: Option<&'a str>,
}

pub(super) fn report_unparsed_shell(
    scan: &mut WorkflowScan<'_>,
    script: &str,
    base_line: usize,
    shell: &str,
) {
    if let Some(rel_line) = find_gh_api_line(script) {
        let line = base_line + rel_line.saturating_sub(1);
        let detail = format!("runs `gh api` under shell `{shell}`, which this rule cannot parse for unquoted path metacharacters");
        scan.diagnostics
            .unanalyzable(scan.policy, unanalyzable_finding(scan.rel, line, &detail));
    }
}

pub(super) fn run_defaults(map: &Mapping) -> RunDefaults<'_> {
    let run = mapping_get(map, "defaults")
        .and_then(Value::as_mapping)
        .and_then(|d| mapping_get(d, "run"))
        .and_then(Value::as_mapping);
    RunDefaults {
        shell: run
            .and_then(|r| mapping_get(r, "shell"))
            .and_then(Value::as_str),
        workdir: run
            .and_then(|r| mapping_get(r, "working-directory"))
            .and_then(Value::as_str),
    }
}

pub(super) fn scalar_name(key: &Value) -> String {
    match key {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => "job".to_owned(),
    }
}

pub(super) fn mapping_get<'a>(map: &'a Mapping, key: &str) -> Option<&'a Value> {
    map.get(Value::String(key.to_owned()))
}
