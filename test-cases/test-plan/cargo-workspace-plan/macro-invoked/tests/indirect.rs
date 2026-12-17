macro_rules! vec {
    () => {
        include_str!(concat!("../fixtures/", "data.txt"))
    };
}

#[test]
fn indirect() {
    assert_eq!(vec!(), "hello\n");
}
