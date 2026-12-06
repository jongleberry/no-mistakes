use super::super::tests::support::OPTIONS;
use super::super::{compile_options, wrapper_rel, Options, UsesSpec};
use super::{is_local_wrapper, literal_u64, normalize_uses, step_label, yaml_got};
use std::path::{Path, PathBuf};

#[test]
fn yaml_helpers_cover_literals_and_labels() {
    use serde_yaml::Value;
    assert_eq!(literal_u64(&Value::Bool(true)), None);
    assert_eq!(literal_u64(&Value::Number((-1i64).into())), None);
    assert_eq!(literal_u64(&Value::Number(2u64.into())), Some(2));
    assert_eq!(normalize_uses(" ./path/ "), "./path");
    assert_eq!(step_label(&serde_yaml::Mapping::new(), 2), "step #3");
    assert_eq!(
        wrapper_rel(
            Path::new("/repo"),
            Path::new("/repo/packages/app/.github/actions/setup-aws/action.yml"),
            &[PathBuf::from("/repo/packages/app")],
        ),
        ".github/actions/setup-aws/action.yml"
    );
    assert_eq!(
        wrapper_rel(
            Path::new("/repo"),
            Path::new("/elsewhere/action.yml"),
            &[PathBuf::from("/repo/packages/app")],
        ),
        "/elsewhere/action.yml"
    );
    assert_eq!(yaml_got(None), "null");
    assert_eq!(yaml_got(Some(&Value::Bool(true))), "true");
    assert_eq!(yaml_got(Some(&Value::Number(90u64.into()))), "90");
    assert_eq!(yaml_got(Some(&Value::String("90".to_string()))), "\"90\"");
    assert_eq!(yaml_got(Some(&Value::Sequence(Vec::new()))), "non-literal");
    assert!(Options::default().forbid_nested_in_composite);
    assert!(Options::default().uses.is_empty());
    let uses = compile_options(serde_yaml::from_str(OPTIONS).unwrap()).uses;
    assert_eq!(
        compile_options(serde_yaml::from_str("uses: ['', '  ', './x']\n").unwrap())
            .uses
            .len(),
        1
    );
    assert!(is_local_wrapper(
        ".github/actions/setup-aws/action.yml",
        &uses
    ));
    assert!(is_local_wrapper(
        ".github/actions/setup-aws/action.yaml",
        &uses
    ));
    assert!(!is_local_wrapper(
        ".github/actions/setup-aws/nested/action.yml",
        &uses
    ));
    assert!(!is_local_wrapper(
        ".github/actions/setup-aws/action.yml",
        &[UsesSpec::Prefix(
            "aws-actions/configure-aws-credentials@".into()
        )]
    ));
    assert!(!is_local_wrapper(
        ".github/actions/setup-aws/action.yml",
        &[UsesSpec::Exact(".github/actions/setup-aws".into())]
    ));
    assert!(is_local_wrapper(
        ".github/actions/setup-aws/action.yml",
        &[UsesSpec::Exact(
            "./.github/actions/setup-aws/action.yml".into()
        )]
    ));
}
