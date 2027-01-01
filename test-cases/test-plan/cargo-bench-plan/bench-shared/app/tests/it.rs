#[path = "../benches/path_shared.rs"]
mod path_shared;

#[test]
fn ok() {
    assert_eq!(app::val(), 1);
    assert_eq!(path_shared::x(), 2);
}
