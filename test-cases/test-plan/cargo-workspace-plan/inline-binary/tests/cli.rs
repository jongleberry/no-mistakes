use assert_cmd::Command;

#[test]
fn exits_with_two() {
    Command::cargo_bin("demo").unwrap().assert().code(2);
}
