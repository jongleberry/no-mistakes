use std::process::Command;

#[test]
fn exits_with_4() {
    let status = Command::new(env!("CARGO_BIN_EXE_tool")).status().unwrap();
    assert_eq!(status.code(), Some(4));
}
