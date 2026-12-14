use super::flags::{basename, is_assign, long_arg, short_kind};
use super::mapping::{classify, Verdict};
use super::publish::publish_hits;
use super::shell::commands;
use super::RULE_ID;
use crate::download_integrity::gha_kind;
use no_mistakes_rule_kernel::finding::RuleFinding;

const WORKFLOW: &str = ".github/workflows/ci.yml";
const ACTION: &str = ".github/actions/local/action.yml";

fn check(rel: &str, source: &str) -> Vec<RuleFinding> {
    let Some(action) = gha_kind(rel) else {
        return Vec::new();
    };
    let source = source.trim_start_matches('\u{feff}');
    let Ok(value) = serde_yaml::from_str(source) else {
        return Vec::new();
    };
    super::check_parsed(rel, source, &value, action)
}

fn spec_of(message: &str) -> String {
    message
        .split(" in `")
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .unwrap_or("")
        .to_string()
}

fn nth_line(text: &str, line: usize) -> &str {
    text.lines().nth(line - 1).expect("line")
}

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

#[test]
fn shell_quotes_flags_and_skipped_service_values() {
    let script = "echo 'a\nb' \"c\\\nd\" \"e\\f\" \"g`h\ni`\" \"j$(k\n(l))\"\ncurl \\\n  -p 5432:5432 # note\ntrue && echo x; echo y || echo z\necho `m\nn` $(o)\necho \\x \"unterminated";
    let cmds = commands(script);
    assert!(cmds.len() > 3);
    assert!(cmds.iter().any(|command| command.dynamic));
    let texts: Vec<_> = cmds
        .iter()
        .flat_map(|c| c.words.iter().map(|w| w.text.as_str()))
        .collect();
    assert!(texts.iter().any(|t| t.contains('b')), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains('f')), "{texts:?}");
    assert!(texts.contains(&"5432:5432"), "{texts:?}");
    assert!(texts.contains(&"x"), "{texts:?}");

    assert_eq!(
        publish_hits("env --chdir=/tmp docker run -p 1:2 img").len(),
        1
    );
    assert_eq!(
        publish_hits("bash -o errexit -c \"docker run -p 1:2 img\"").len(),
        1
    );
    assert!(publish_hits("bash -e echo").is_empty());
    assert!(publish_hits("bash -cdocker").is_empty());

    let source = "\
on: push
jobs:

  # gap
  build:
    services:
      pg: postgres
      real:
        ports: [\"1:2\"]
concurrency: cancel
";
    let findings = check(WORKFLOW, source);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("service `real`"));
    assert!(nth_line(source, findings[0].line).contains("1:2"));

    let prefixed = "on: push\njobs:\n  build:\n    services:\n      pg:\n        ports:\n          - 15432:5432\n          - 5432:5432\n";
    let findings = check(WORKFLOW, prefixed);
    let short = findings
        .iter()
        .find(|f| f.message.contains("in `5432:5432`"))
        .unwrap();
    let line = nth_line(prefixed, short.line);
    assert!(
        line.contains("- 5432:5432") && !line.contains("15432"),
        "{line}"
    );
}

#[test]
fn parser_edges_cover_wrappers_hosts_and_yaml_shapes() {
    for spec in [
        "",
        "1 2",
        "80/http",
        "80/tcp/udp",
        "[]:1:2",
        "a:b:c:d",
        "[::1]:a:b:c",
        "${unclosed:80",
        "$:80",
        "${{PORT}}x:80",
        "${{a${{b}}}}:80",
        "${{ PORT:80",
        "0-0-0:80",
        "1-2-3:80",
        "${a{b}}:80",
        "${}:80",
    ] {
        assert!(matches!(classify(spec), Verdict::Silent), "{spec}");
    }
    for spec in ["[::1]::80", "80", "0-0:80", "00:80", "${{PORT}}:80"] {
        assert!(matches!(classify(spec), Verdict::Allowed), "{spec}");
    }
    assert!(matches!(classify("9:8/sctp"), Verdict::Literal(_)));
    assert!(matches!(classify("[::1]:9:80"), Verdict::Literal(_)));
    assert_eq!(short_kind('z'), None);
    assert_eq!(short_kind('q'), Some(false));
    assert_eq!(long_arg("nope"), None);
    assert!(!is_assign("1=x"));
    assert!(!is_assign("echo"));
    assert_eq!(basename(r"C:\docker"), "docker");

    let hit = |s: &str| publish_hits(s);
    assert!(hit("docker run -p 1:2 \"").is_empty());
    assert!(hit("docker build -p 1:2 img").is_empty());
    assert!(hit("docker container build -p 1:2 img").is_empty());
    assert!(hit("docker run -z -p 1:2 img").is_empty());
    assert!(hit("docker run --publish").is_empty());
    assert_eq!(hit("docker run --mystery=1 -p 1:2 img").len(), 1);
    assert_eq!(hit("docker run --rm=true -p 3:4 img").len(), 1);
    assert_eq!(hit("docker run --memory $(echo 1) -p 5:6 img").len(), 1);
    assert_eq!(hit("docker run -p=7:8 img").len(), 1);
    assert_eq!(hit("sudo -E -n -H -u root docker run -p 1:2 img").len(), 1);
    assert!(hit("sudo -u").is_empty());
    assert_eq!(hit("sudo --preserve-env docker run -p 1:2 img").len(), 1);
    assert_eq!(
        hit("sudo --preserve-env=PATH docker run -p 1:2 img").len(),
        1
    );
    assert_eq!(hit("env FOO=1 docker run -p 1:2 img").len(), 1);
    assert_eq!(hit("env -i -u NAME docker run -p 1:2 img").len(), 1);
    assert_eq!(
        hit("env --ignore-environment --unset=FOO docker run -p 1:2 img").len(),
        1
    );
    assert_eq!(hit("timeout 60 docker run -p 1:2 img").len(), 1);
    assert_eq!(
        hit("timeout --foreground 60s docker run -p 1:2 img").len(),
        1
    );
    assert_eq!(hit("nice -n 5 docker run -p 1:2 img").len(), 1);
    assert_eq!(hit("stdbuf -oL docker run -p 1:2 img").len(), 1);
    assert_eq!(hit("echo pg | xargs docker run -p 1:2 img").len(), 1);
    assert_eq!(hit("echo pg | xargs -n 1 docker run -p 1:2 img").len(), 1);
    assert_eq!(hit("echo pg | xargs -i docker run -p 1:2 img").len(), 1);
    assert_eq!(hit("sudo -i docker run -p 1:2 img").len(), 1);
    assert_eq!(hit("bash -O extglob -c \"docker run -p 1:2 img\"").len(), 1);
    assert_eq!(hit("setsid docker run -p 1:2 img").len(), 1);
    assert_eq!(hit("echo pg | xargs -t docker run -p 1:2 img").len(), 1);
    assert_eq!(hit("docker --debug run -p 1:2 img").len(), 1);
    assert_eq!(hit("docker run -q -p 1:2 img").len(), 1);
    assert_eq!(hit("docker create -p 1:2 img").len(), 1);
    assert_eq!(hit("docker container create -p 1:2 img").len(), 1);
    assert_eq!(hit("docker --context ci run -p 1:2 img").len(), 1);
    assert_eq!(hit("docker --context=ci create -p 1:2 img").len(), 1);
    assert_eq!(
        hit("docker -D --log-level info --config /tmp -H tcp://127.0.0.1:2375 run -p 1:2 img")
            .len(),
        1
    );
    assert_eq!(hit("() docker run -p 1:2 img").len(), 1);
    assert_eq!(hit("(FOO=1) docker run -p 2:3 img").len(), 1);
    assert_eq!(hit("time ! { docker run -p 4:5 img; }").len(), 1);
    assert_eq!(
        hit("cat <<\"EOF\"\ninner\nEOF\ndocker run -p 6:7 img").len(),
        1
    );
    assert_eq!(hit("cat << EOF\nx\nEOF\ndocker run -p 1:2 img").len(), 1);
    assert!(hit("cat<<EOF\ndocker run -p 1:2 img\nEOF").is_empty());
    assert_eq!(
        hit("cat <<-EOF\n\tinner\nEOF\ndocker run -p 8:9 img").len(),
        1
    );
    assert!(hit("cat <<EOF\ninner").is_empty());
    assert_eq!(hit("echo <<<text\ndocker run -p 1:2 img").len(), 1);
    assert_eq!(hit("echo <(cat) >(tee)\ndocker run -p 1:2 img").len(), 1);
    assert!(hit("echo `unterminated").is_empty());
    assert!(hit("echo $(echo hi").is_empty());
    assert_eq!(hit("docker run -p 1:2 $(echo").len(), 1);
    assert_eq!(hit("docker run -p 1:2 `echo").len(), 1);
    assert!(hit("docker run -p $(echo").is_empty());
    assert_eq!(hit("(( n = 1 << 3 ))\ndocker run -p 1:2 img").len(), 1);
    assert_eq!(hit("((n=1<<3))\ndocker run -p 1:2 img").len(), 1);
    assert_eq!(hit("let n=1<<3\ndocker run -p 1:2 img").len(), 1);
    let quoted_arith = hit("cat \"((\" <<EOF\ndocker run -p 1:2 a\nEOF\ndocker run -p 3:4 b");
    assert_eq!(quoted_arith.len(), 1);
    assert_eq!(quoted_arith[0].spec, "3:4");
    let quoted = commands("echo $(echo 'a)' \"b)\")\necho \"a\nb\" \"trail\\");
    assert!(quoted.len() >= 2 && quoted.iter().any(|c| c.dynamic));

    assert_eq!(
        check(
            WORKFLOW,
            "on: push\njobs:\n  1:\n    steps:\n      - run: docker run -p 1:2 img\n"
        )[0]
        .target
        .as_deref(),
        Some("1")
    );
    assert_eq!(
        check(
            WORKFLOW,
            "on: push\njobs:\n  true:\n    steps:\n      - run: docker run -p 1:2 img\n"
        )[0]
        .target
        .as_deref(),
        Some("true")
    );
    assert_eq!(
        check(
            WORKFLOW,
            "on: push\njobs:\n  \"\":\n    steps:\n      - run: docker run -p 1:2 img\n"
        )[0]
        .target
        .as_deref(),
        Some("job")
    );
    for source in [
        "on: push\njobs:\n  build: null\n",
        "on: push\njobs:\n  build:\n    runs-on: x\n",
        "on: push\njobs:\n  build:\n    steps:\n      - 1\n",
        "name: a\nruns:\n  using: composite\n",
        "name: a\nruns:\n  using: composite\n  steps:\n    - uses: actions/checkout@v4\n",
    ] {
        let rel = if source.contains("jobs:") {
            WORKFLOW
        } else {
            ACTION
        };
        assert!(check(rel, source).is_empty(), "{source}");
    }
    let folded = "on: push\njobs:\n  build:\n    steps:\n      - run: >\n          docker run -p\n          5432:5432 postgres\n";
    let findings = check(WORKFLOW, folded);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(nth_line(folded, findings[0].line).contains("5432:5432"));

    let services = "\
on: push
jobs:
  svc:
    services:
      pg:
        ports: [\"9:9\", \"$PORT:1\"]

      extra:
        ports:
          - \"8:8\" # pinned
    container: ubuntu
    steps:
      - run: echo ok
";
    let findings = check(WORKFLOW, services);
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert!(findings.iter().any(|f| f.line == 6
        && f.message.contains("service `pg`")
        && f.message.contains("in `9:9`")));
    assert!(findings
        .iter()
        .any(|f| f.message.contains("service `extra`") && f.message.contains("in `8:8`")));
}

#[test]
fn saved_workflow_covers_optional_wrapper_arguments_and_port_variables() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules")
        .join(RULE_ID)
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
