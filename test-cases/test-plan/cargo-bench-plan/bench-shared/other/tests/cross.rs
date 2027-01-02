#[path = "../../helper.rs"]
mod helper;

#[path = "../../app/benches/cross_shared.rs"]
mod cross_shared;

#[test]
fn cross_ok() {
    assert!(!helper::INPUT.is_empty());
    assert_eq!(cross_shared::cross(), 4);
}
