#![cfg(test)]

#[path = "coating/tests/finish.rs"]
mod finish;

#[test]
fn measures_finish() {
    assert_eq!(finish::FINISH, 4);
}
