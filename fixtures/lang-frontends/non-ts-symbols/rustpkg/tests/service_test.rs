use rustpkg::greeter::Greeter;
use rustpkg::service::greet_user;

#[test]
fn greets_world() {
    let _g = Greeter;
    assert_eq!(greet_user("world"), "Hello, world");
}
