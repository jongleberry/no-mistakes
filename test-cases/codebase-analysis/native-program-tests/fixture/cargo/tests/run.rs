use std::process::Command;

#[test]
fn prints_the_greeting() {
    let output = Command::new(env!("CARGO_BIN_EXE_greet")).output().unwrap();
    assert_eq!(output.stdout, b"hello\n");
}
