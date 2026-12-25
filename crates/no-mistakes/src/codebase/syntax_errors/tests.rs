use super::{from_root, shorten};
use crate::codebase::check_outcome::CheckFailure;
use std::path::Path;

const ROOT: &str = "/repo";

fn failure(file: &str, message: &str) -> String {
    let mut failure = CheckFailure::new("rule", message);
    failure.file = Some(file.into());
    shorten(Path::new(ROOT), &mut failure);
    failure.message
}

#[test]
fn command_errors_name_the_file_from_the_root() {
    let error = |text: &str| from_root(Path::new(ROOT), anyhow::anyhow!(text.to_owned()));
    assert_eq!(
        error("/repo/src/bad.ts:1:14: syntax error: Unexpected token").to_string(),
        "src/bad.ts:1:14: syntax error: Unexpected token"
    );
    assert_eq!(
        error("/elsewhere/bad.ts:1:14: syntax error: Unexpected token").to_string(),
        "/elsewhere/bad.ts:1:14: syntax error: Unexpected token"
    );
    assert_eq!(
        error("reading /repo/src/bad.ts").to_string(),
        "reading /repo/src/bad.ts"
    );
}

#[test]
fn an_incomplete_entry_names_its_file_once() {
    let text = "/repo/src/bad.ts:1:14: syntax error: Unexpected token";
    let position = "1:14: syntax error: Unexpected token";
    assert_eq!(failure("/repo/src/bad.ts", text), position);
    assert_eq!(failure("src/bad.ts", text), position);
    assert_eq!(failure("src/bad.ts", position), position);
    assert_eq!(
        failure("playwright.config.ts", text),
        "src/bad.ts:1:14: syntax error: Unexpected token"
    );
    assert_eq!(
        failure("src/bad.ts", &format!("required source failed: {text}")),
        "required source failed: src/bad.ts:1:14: syntax error: Unexpected token"
    );
}
