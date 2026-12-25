use std::process::Command;

#[test]
fn exits_with_3() {
    let status = Command::new(env!("CARGO_BIN_EXE_app")).status().unwrap();
    assert_eq!(status.code(), Some(3));
}
