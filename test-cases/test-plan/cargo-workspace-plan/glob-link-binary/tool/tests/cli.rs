use assert_cmd::Command;

#[test]
fn exits_with_4() {
    Command::cargo_bin("tool").unwrap().assert().code(4);
}
