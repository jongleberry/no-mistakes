use assert_cmd::Command;

#[test]
fn exits_with_3() {
    Command::cargo_bin("app").unwrap().assert().code(3);
}
