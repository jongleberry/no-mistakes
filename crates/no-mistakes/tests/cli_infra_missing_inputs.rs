use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/terraform-basic/fixture")
}

#[test]
fn infra_queries_reject_mistyped_inputs_and_allow_declared_unreferenced_address() {
    let root = root();
    let cases = [
        vec!["infra", "outputs", "infra/modules/missing"],
        vec!["infra", "test-for", "infra/envs/prod/missing.tf"],
        vec!["infra", "resource-refs", "aws_route53_record.typo"],
    ];
    for args in cases {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(args)
            .arg("--root").arg(&root).arg("--json")
            .output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("error:"));
    }
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["infra", "resource-refs", "aws_route53_record.foo", "--root"])
        .arg(root).arg("--json").output().unwrap();
    assert!(output.status.success(), "{output:?}");
}
