use super::*;
use tests::*;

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
fn a_leading_command_substitution_does_not_hide_docker() {
    for script in [
        "$(command -v sudo) docker run -p 5432:5432 postgres",
        "`command -v sudo` docker run -p 5432:5432 postgres",
    ] {
        assert_eq!(publish_hits(script).len(), 1, "{script}");
    }
}

#[test]
fn quoted_env_unset_and_time_forms_behave_accurately() {
    let (hits, unknown) = publish::publish_scan("env -u \"$DROP\" docker run -p 5432:5432 image");
    assert_eq!((hits.len(), unknown.len()), (1, 0));
    let (hits, unknown) = publish::publish_scan("env -u $DROP docker run -p 5432:5432 image");
    assert_eq!((hits.len(), unknown.len()), (0, 1));
    assert!(publish_hits("time -o timing.log docker run -p 5432:5432 image").is_empty());
    assert_eq!(
        publish_hits("/usr/bin/time -o timing.log docker run -p 5432:5432 image").len(),
        1
    );
}
