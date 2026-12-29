use super::super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_template_suppression() {
    let root = rules_path("postgres-no-offset", "fixture", "template-suppression");
    let hosts = root.with_file_name("template-suppression-hosts");
    let mut cases = [".no-mistakes.yml", "ignore.yml", "ratchet.yml"]
        .map(|f| (f, root.clone(), root.join(f)))
        .to_vec();
    cases.push(("hosts", hosts.clone(), hosts.join(".no-mistakes.yml")));
    let reports = assert_saved_fixture_report("postgres_template_suppression", &cases, &[], &[]);
    let findings = reports["hosts"]["report"]["rules"].as_array().unwrap();
    // Each file pairs a failed attempt with the same query using the printed directive.
    let cases = [
        ("later.ts", 3, "--"),
        ("load.cs", 5, "//"),
        ("load.js", 2, "//"),
        ("load.py", 4, "#"),
        ("load.rs", 2, "//"),
        ("load.swift", 4, "//"),
    ];
    assert_eq!(findings.len(), cases.len());
    for (file, line, marker) in cases {
        let finding = findings.iter().find(|f| f["file"] == file).unwrap();
        assert_eq!(finding["line"], line, "{file}");
        let directive = format!("{marker} no-mistakes-disable-next-line postgres-no-offset");
        assert!(
            finding["message"].as_str().unwrap().contains(&directive),
            "{file}"
        );
        let source = std::fs::read_to_string(hosts.join(file)).unwrap();
        assert!(
            source.lines().any(|text| text.trim() == directive),
            "{file}"
        );
    }
}
