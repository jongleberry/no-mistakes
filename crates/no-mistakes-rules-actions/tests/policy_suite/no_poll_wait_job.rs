use crate::common::{load_rule_config, rule_dir, suppress_findings};
use no_mistakes_rules_actions::no_poll_wait_job::{check_parsed, compile, Options, RULE_ID};
use no_mistakes_rules_actions::script_expressions::gha_kind;

#[test]
fn saved_fixtures_report_only_configured_waiting_loops() {
    let run = |name: &str, config: &str| {
        let base = rule_dir(RULE_ID);
        let root = base.join("fixture").join(name);
        let (opts, _, _): (Options, _, _) =
            load_rule_config(&base.join("configs").join(config), RULE_ID);
        let polls = compile(&opts).unwrap();
        let names: &[&str] = match name {
            "report" => &[
                ".github/actions/wait/action.yml",
                ".github/workflows/wait.yml",
            ],
            "pass" => &[".github/workflows/pass.yml"],
            _ => &[".github/workflows/retry.yml"],
        };
        let mut findings = Vec::new();
        for rel in names {
            let source = std::fs::read_to_string(root.join(rel)).unwrap();
            let Some(action) = gha_kind(rel) else {
                continue;
            };
            let trimmed = source.trim_start_matches('\u{feff}');
            let Ok(value) = serde_yaml::from_str(trimmed) else {
                continue;
            };
            findings.extend(check_parsed(
                rel,
                trimmed,
                &value,
                action,
                &polls,
                opts.ignore_for_loops,
            ));
        }
        suppress_findings(&root, &mut findings);
        findings
    };
    assert_eq!(run("report", "report.yml").len(), 4);
    assert!(run("pass", "report.yml").is_empty());
    assert!(run("report", "unconfigured.yml").is_empty());
    assert_eq!(run("bounded", "report.yml").len(), 1);
    assert!(run("bounded", "bounded.yml").is_empty());
}
