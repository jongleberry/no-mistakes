#[path = "helper_user/broken_helper.rs"]
mod broken_helper;

#[test]
fn uses_helper() {
    let _ = include_str!("../fixtures/data.txt");
    broken_helper::answer();
}
