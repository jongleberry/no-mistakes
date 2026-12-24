use assert_cmd::Command;

#[test]
fn accepts_the_limit() {
    Command::cargo_bin("tool").unwrap().assert().success();
}
