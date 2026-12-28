use super::super::scan::Step;
use super::{local_action_dir, proves};

#[test]
fn local_action_dirs_reject_parents_and_keep_quotes() {
    assert_eq!(
        local_action_dir("\"./.github/actions/lock-digest\""),
        Some(".github/actions/lock-digest")
    );
    assert!(local_action_dir("actions/cache@v4").is_none());
    assert!(local_action_dir("./../widgets").is_none());
    assert_eq!(local_action_dir("./"), Some(""));
    assert_eq!(local_action_dir("./."), Some(""));
    assert_eq!(local_action_dir("./tool/"), Some("tool"));
    assert!(local_action_dir("./.github//actions").is_none());
}

#[test]
fn composite_edges_without_a_named_run_are_not_proof() {
    let step = Step {
        line: 1,
        id: Some("lock".into()),
        uses: Some("./.github/actions/lock-digest".into()),
        run: None,
        path: None,
        key: None,
        restore_keys: None,
    };
    let key = "widgets-${{ steps.lock.outputs.digest }}";
    let prove = |source: &str| proves(&step, key, "widgets.lock", &|_| Some(source.to_string()));
    let numbered = "\
name: Lock digest
outputs:
  ? 7
  :
    value: ${{ steps.lock.outputs.digest }}
runs:
  using: composite
  steps:
    - id: lock
      run: echo \"digest=constant\" >> \"$GITHUB_OUTPUT\"
";
    let parsed = serde_yaml::from_str::<serde_yaml::Value>(numbered).unwrap();
    let output_key = parsed["outputs"]
        .as_mapping()
        .unwrap()
        .keys()
        .next()
        .unwrap();
    assert!(output_key.as_str().is_none(), "{output_key:?}");
    assert!(!prove(numbered));
    assert!(!prove(
        "name: Lock digest\n\
         outputs:\n\
           digest:\n\
             value: ${{ steps.lock.outputs.digest }}\n\
         runs:\n\
           using: composite\n\
           steps:\n\
             - run: echo \"digest=constant\" >> \"$GITHUB_OUTPUT\"\n"
    ));
    assert!(!prove(
        "name: Lock digest\n\
         outputs:\n\
           digest:\n\
             value: ${{ steps.lock.outputs.digest }}\n\
         runs:\n\
           using: composite\n\
           steps:\n\
             - id: lock\n\
               uses: ./widgets\n"
    ));
}
