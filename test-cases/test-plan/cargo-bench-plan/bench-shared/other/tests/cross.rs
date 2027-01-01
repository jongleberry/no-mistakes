#[path = "../../app/benches/cross_shared.rs"]
mod cross_shared;

#[test]
fn cross_ok() {
    assert_eq!(cross_shared::cross(), 4);
}
