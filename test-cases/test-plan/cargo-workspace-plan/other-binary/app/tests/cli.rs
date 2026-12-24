use assert_cmd::Command;

#[test]
fn exits_with_two() {
    Command::cargo_bin("app").unwrap().assert().code(2);
}
