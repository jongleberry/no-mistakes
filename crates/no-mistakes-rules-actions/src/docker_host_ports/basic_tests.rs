use super::*;
use tests::*;

#[test]
fn dynamic_or_unparsed_commands_stay_silent() {
    assert!(check("README.md", "run: docker run -p 5432:5432 postgres\n").is_empty());
    assert!(check(WORKFLOW, "jobs: [\n").is_empty());
    let silent = [
        "on: push\njobs:\n  build:\n    steps:\n      - run: docker run -p $(echo 1) img\n",
        "on: push\njobs:\n  build:\n    steps:\n      - run: docker run --mystery 1 -p 5432:5432 postgres\n",
        "on: push\njobs:\n  build:\n    steps:\n      - run: docker run postgres -p 5432:5432\n",
        "on: push\njobs:\n  build:\n    steps:\n      - run: echo docker run -p 5432:5432\n",
        "name: ci\n",
        "on: push\njobs: []\n",
    ];
    for source in silent {
        assert!(check(WORKFLOW, source).is_empty(), "{source}");
    }
    let later = "\
on: push
jobs:
  build:
    steps:
      - run: docker run -p $(echo 1) img && docker run -p 5432:5432 postgres
";
    let findings = check(WORKFLOW, later);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("step 1"));
    assert_eq!(spec_of(&findings[0].message), "5432:5432");
}

#[test]
fn literal_mappings_and_compact_steps_report_expected_lines() {
    let source = "\
on: push
jobs:
  build:
    steps:
      - run: docker run -p 5432:5432 -p 127.0.0.1::80 postgres
";
    let findings = check(WORKFLOW, source);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("pins host port `5432`"));
    assert!(findings[0]
        .message
        .contains("Hosted and shared runners collide"));
    assert!(findings[0].message.contains("127.0.0.1::5432"));
    assert!(findings[0].message.contains("0:5432"));
    assert!(findings[0].message.contains("not judged"));
    assert!(!findings[0].message.contains("$PORT:5432"));
    assert_eq!(findings[0].rule, RULE_ID);
    assert_eq!(findings[0].target.as_deref(), Some("build"));

    let compact = "\
on: push
jobs:
  a:
    runs-on: ubuntu-latest
    steps:
    - run: docker run -p 5432:5432 postgres
";
    let findings = check(WORKFLOW, compact);
    assert_eq!(findings.len(), 1, "{findings:?}");
    let line = nth_line(compact, findings[0].line);
    assert!(
        line.starts_with("    - run:") && line.contains("5432:5432"),
        "{line}"
    );
    let crlf_findings = check(WORKFLOW, &compact.replace('\n', "\r\n"));
    assert_eq!(crlf_findings.len(), 1, "{crlf_findings:?}");
    assert_eq!(crlf_findings[0].line, findings[0].line);
    assert_eq!(check(WORKFLOW, &format!("\u{feff}{compact}")).len(), 1);
}

#[test]
fn flow_and_same_column_service_ports_use_the_parsed_value() {
    let same = "\
on: push
jobs:
  t:
    services:
      pg:
        image: postgres
        ports:
        - 6001:5432
    steps:
      - run: echo
";
    let findings = check(WORKFLOW, same);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(nth_line(same, findings[0].line).contains("6001:5432"));
    assert!(findings[0].message.contains("service `pg`"));

    let quoted =
        "on: push\n\"jobs\":\n  build:\n    services:\n      pg:\n        ports: [\"1:2\"]\n";
    let findings = check(WORKFLOW, quoted);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("in `1:2`"));

    let allocated = "on: push\njobs:\n  t:\n    container: { image: ubuntu, ports: [6004] }\n    steps:\n      - run: echo\n";
    assert!(check(WORKFLOW, allocated).is_empty());
    assert!(check(
        WORKFLOW,
        "on: push\njobs:\n  t:\n    steps:\n      - run: bash -c \"docker run -p $(echo 1:2) pg\"\n"
    )
    .is_empty());
}
