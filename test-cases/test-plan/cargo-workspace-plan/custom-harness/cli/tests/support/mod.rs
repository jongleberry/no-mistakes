use std::process::Command;

pub fn exits_with_the_version() {
    let status = Command::new("target/debug/cli").status().unwrap();
    assert_eq!(status.code(), Some(1));
}
