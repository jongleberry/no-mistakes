use super::{compile, lines, scan, Options, RULE_ID};
use serde_yaml::Value;
use std::path::{Path, PathBuf};

fn rule_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-env-policy")
}

fn read_source(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

fn config_options(config_path: &Path) -> Options {
    let value: serde_yaml::Value = serde_yaml::from_str(&read_source(config_path)).unwrap();
    let options = value
        .get("rules")
        .and_then(serde_yaml::Value::as_sequence)
        .and_then(|rules| rules.first())
        .and_then(|rule| rule.get("options"))
        .cloned()
        .unwrap_or(serde_yaml::Value::Null);
    serde_yaml::from_value(options).unwrap()
}

fn check_files(
    root: &Path,
    config_path: &Path,
    files: &[PathBuf],
) -> Vec<no_mistakes_rule_kernel::finding::RuleFinding> {
    let opts = config_options(config_path);
    let policy = compile(&opts).unwrap();
    let mut findings: Vec<_> = files
        .iter()
        .flat_map(|file| {
            let source = read_source(file);
            let rel = file
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let value = serde_yaml::from_str(&source).unwrap_or(serde_yaml::Value::Null);
            super::check_parsed(&rel, &source, &value, &policy).0
        })
        .collect();
    findings.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    findings
}

fn config(name: &str) -> PathBuf {
    rule_root().join("configs").join(name)
}

fn locate(source: &str, path: &[lines::Seg]) -> usize {
    lines::locate(lines::parse(source).as_ref(), path)
}

#[test]
fn violations_report_every_scope() {
    let root = rule_root().join("fixture/violations");
    let files = [
        root.join(".github/workflows/ci.yml"),
        root.join(".github/actions/setup/action.yml"),
    ];
    let found = check_files(&root, &config("policy.yml"), &files);
    let lines: Vec<_> = found.iter().map(|f| (f.file.as_str(), f.line)).collect();
    assert_eq!(
        lines,
        [
            (".github/actions/setup/action.yml", 9),
            (".github/workflows/ci.yml", 4),
            (".github/workflows/ci.yml", 10),
            (".github/workflows/ci.yml", 20),
            (".github/workflows/ci.yml", 23),
        ]
    );
    assert!(found.iter().all(|f| f.rule == RULE_ID));
}

#[test]
fn quoted_hash_does_not_start_a_comment() {
    let root = rule_root().join("fixture/quoted-hash");
    let files = [root.join(".github/workflows/ci.yml")];
    let found = check_files(&root, &config("quoted.yml"), &files);
    let lines: Vec<_> = found.iter().map(|f| f.line).collect();
    assert_eq!(lines, [7, 8]);
    assert!(found[1].message.contains("`./init #2.sh`"));
}

#[test]
fn pass_and_empty_report_nothing() {
    let pass = rule_root().join("fixture/pass");
    let file = pass.join(".github/workflows/ci.yml");
    assert!(check_files(&pass, &config("policy.yml"), std::slice::from_ref(&file)).is_empty());
    assert!(check_files(&pass, &config("empty.yml"), &[file]).is_empty());
}

#[test]
fn conflicting_options_are_a_configuration_error() {
    let opts: Options = serde_yaml::from_str("required: {A: x}\nforbidden: [A]").unwrap();
    assert!(compile(&opts).is_err());
    let opts: Options = serde_yaml::from_str("required: {A: [x]}").unwrap();
    assert!(compile(&opts).is_err());
}

#[test]
fn option_validation_messages_are_stable() {
    let opts: Options = serde_yaml::from_str("forbidden: [' ']").unwrap();
    assert_eq!(
        compile(&opts).err().unwrap().to_string(),
        "invalid options for rule `github-actions-env-policy` at options.forbidden[0]: must be nonblank"
    );

    let opts: Options = serde_yaml::from_str("include: ['[unclosed']").unwrap();
    let error = compile(&opts).err().unwrap();
    assert_eq!(error.to_string(), "options.include");
    assert_eq!(
        format!("{error:#}"),
        "options.include: error parsing glob '[unclosed': unclosed character class; missing ']'"
    );
}

#[test]
fn non_scalar_value_is_a_mismatch_and_numbers_compare_as_text() {
    let opts: Options = serde_yaml::from_str("required: {LEVEL: 1}").unwrap();
    let policy = compile(&opts).unwrap();
    let source = "env:\n  LEVEL: 1\njobs:\n  a:\n    env: {LEVEL: [x]}\n";
    let value: Value = serde_yaml::from_str(source).unwrap();
    let found = scan::check_parsed("w.yml", source, &value, &policy).0;
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].line, 5);
}

#[test]
fn locate_handles_same_indent_sequences() {
    use lines::Seg;
    let source = "jobs:\n  a:\n    steps:\n    - run: x\n    - run: y\n      env:\n        K: v\n";
    let at = [
        Seg::Key("jobs".into()),
        Seg::Key("a".into()),
        Seg::Key("steps".into()),
        Seg::Idx(1),
        Seg::Key("env".into()),
        Seg::Key("K".into()),
    ];
    assert_eq!(locate(source, &at), 7);
}

#[test]
fn locate_matches_quoted_keys() {
    use lines::Seg;
    let source = "\"env\":\n  'POLICY': wrong\n";
    let at = [Seg::Key("env".into()), Seg::Key("POLICY".into())];
    assert_eq!(locate(source, &at), 2);
}

#[test]
fn odd_shapes_are_skipped_or_fall_back_to_the_parent_line() {
    let opts: Options = serde_yaml::from_str("required: {A: ''}\nforbidden: [B]").unwrap();
    let policy = compile(&opts).unwrap();
    let source = "env: [a]\n1: x\njobs:\n  1:\n    env: {B: v}\n  s: skip\n  t:\n    env: {B: v, 2: x, A: z}\n    steps:\n      - skip\n      - env: {A: ''}\n\"q: [\n";
    let value: Value = serde_yaml::from_str(source).unwrap_or(Value::Null);
    assert!(scan::check_parsed("w.yml", source, &value, &policy)
        .0
        .is_empty());
    let source = "jobs:\n  1:\n    env: {B: v}\n  s: skip\n  t:\n    env: {B: v, 2: x, A: z}\n    steps:\n      - skip\n      - env: {A: ''}\nenv: [a]\n";
    let value: Value = serde_yaml::from_str(source).unwrap();
    let (found, undecidable) = scan::check_parsed("w.yml", source, &value, &policy);
    assert_eq!(found.iter().map(|f| f.line).collect::<Vec<_>>(), [6, 6]);
    assert_eq!(
        undecidable.iter().map(|f| f.line).collect::<Vec<_>>(),
        [10, 1, 4, 8]
    );
}

#[test]
fn composite_shapes_and_unterminated_quotes() {
    let opts: Options = serde_yaml::from_str("forbidden: [B]").unwrap();
    let policy = compile(&opts).unwrap();
    for (source, expected_undecidable) in [
        ("runs:\n  using: node20\n  steps:\n    - env: {B: v}\n", 0),
        ("runs:\n  using: composite\n  steps: none\n", 1),
        ("runs: none\n", 1),
    ] {
        let value: Value = serde_yaml::from_str(source).unwrap();
        let (found, undecidable) = scan::check_parsed("a.yml", source, &value, &policy);
        assert!(found.is_empty());
        assert_eq!(undecidable.len(), expected_undecidable, "{source}");
    }
    use lines::Seg;
    assert_eq!(locate("\"env: x\n", &[Seg::Key("env".into())]), 1);
    assert_eq!(locate("", &[Seg::Key("env".into())]), 1);
    assert_eq!(locate("a: 1\n", &[Seg::Key("b".into()), Seg::Idx(0)]), 1);
}

#[test]
fn expression_equal_to_required_is_still_unanalyzable() {
    let opts: Options = serde_yaml::from_str("required: {P: '${{ vars.P }}'}").unwrap();
    let policy = compile(&opts).unwrap();
    let source = "env:\n  P: ${{ vars.P }}\n";
    let value: Value = serde_yaml::from_str(source).unwrap();
    let (findings, undecidable) = scan::check_parsed("w.yml", source, &value, &policy);
    assert!(findings.is_empty());
    assert_eq!(undecidable.len(), 1);
    assert_eq!(undecidable[0].line, 2);
}

#[test]
fn yaml_merge_keys_and_stepless_composite_actions_are_handled() {
    let opts: Options = serde_yaml::from_str("forbidden: [B]").unwrap();
    let policy = compile(&opts).unwrap();
    let workflow = "x-base: &base\n  B: v\n<<: *base\njobs:\n  <<: *base\n  unit:\n    env:\n      <<: *base\n";
    let value: Value = serde_yaml::from_str(workflow).unwrap();
    let (findings, undecidable) = scan::check_parsed("w.yml", workflow, &value, &policy);
    assert!(findings.is_empty());
    assert_eq!(
        undecidable.iter().map(|f| f.line).collect::<Vec<_>>(),
        [3, 5, 8]
    );
    let action = "x-base: &base\n  using: composite\nruns:\n  <<: *base\n  using: composite\n";
    let value: Value = serde_yaml::from_str(action).unwrap();
    let (findings, undecidable) = scan::check_parsed("a.yml", action, &value, &policy);
    assert!(findings.is_empty());
    assert_eq!(undecidable.iter().map(|f| f.line).collect::<Vec<_>>(), [4]);
}
