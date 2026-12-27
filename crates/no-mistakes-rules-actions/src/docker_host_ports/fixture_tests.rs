use super::*;
use tests::*;

#[test]
fn saved_workflow_covers_optional_wrapper_arguments_and_port_variables() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules")
        .join(tests::RULE_ID)
        .join("fixture/3304-wrappers");
    let mut findings = Vec::new();
    for file in [".github/workflows/ci.yml", ".github/workflows/matrix.yml"] {
        let source = std::fs::read_to_string(root.join(file)).unwrap();
        findings.extend(check(file, &source));
    }
    let finding = findings
        .iter()
        .filter(|f| f.file.ends_with("ci.yml"))
        .find(|f| f.message.contains("in `15432:5432`"))
        .expect("literal timeout mapping");
    assert_eq!(finding.line, 9, "{finding:?}");
    let source = std::fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap();
    assert_eq!(
        nth_line(&source, finding.line),
        "      - run: timeout -k 5s 30s docker run --publish 15432:5432 postgres"
    );
    let mut observed: Vec<_> = findings
        .iter()
        .map(|f| {
            let file = if f.file.ends_with("ci.yml") {
                "ci.yml"
            } else if f.file.ends_with("matrix.yml") {
                "matrix.yml"
            } else {
                panic!("unexpected workflow path: {f:?}");
            };
            (file.to_string(), f.line, spec_of(&f.message))
        })
        .collect();
    observed.sort();
    assert_eq!(
        observed,
        [
            ("ci.yml".into(), 5, "1:2".into()),
            ("ci.yml".into(), 7, "1:2".into()),
            ("ci.yml".into(), 9, "15432:5432".into()),
            ("ci.yml".into(), 16, "9:5432/udp".into()),
            ("ci.yml".into(), 17, "[::1]:8:5432/tcp".into()),
            ("matrix.yml".into(), 5, "6001:5432".into()),
            ("matrix.yml".into(), 6, "6002:5432".into()),
            ("matrix.yml".into(), 7, "6003:5432".into()),
            ("matrix.yml".into(), 8, "6004:5432".into()),
            ("matrix.yml".into(), 9, "6005:5432".into()),
        ]
    );
}

#[test]
fn matrix_expressions_choose_commands_but_not_arguments() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules")
        .join(tests::RULE_ID)
        .join("fixture/operands");
    for file in [
        ".github/workflows/commands.yml",
        ".github/workflows/arguments.yml",
    ] {
        let source = std::fs::read_to_string(root.join(file)).unwrap();
        let value: serde_yaml::Value = serde_yaml::from_str(&source).unwrap();
        let steps = value["jobs"]["preview"]["steps"].as_sequence().unwrap();
        // Four shell forms, seven command names and six positions.
        assert_eq!(steps.len(), 4 * 7 * 6);
        let lines = crate::script_expressions::step_run_lines(&source, false);
        let expected: Vec<_> = lines
            .iter()
            .filter(|_| file.ends_with("commands.yml"))
            .map(|step| step.item_line)
            .collect();
        for workspace in [false, true] {
            let (hits, unknown) =
                check_parsed_with_workspace(file, &source, &value, false, workspace);
            assert!(hits.is_empty(), "{file} {workspace}");
            let actual: Vec<_> = unknown.iter().map(|hit| hit.line).collect();
            assert_eq!(actual, expected, "{file} {workspace}");
        }
    }
}
