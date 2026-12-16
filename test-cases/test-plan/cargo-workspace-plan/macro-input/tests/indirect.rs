macro_rules! vec {
    () => {
        include_str!(concat!("../fixtures/", "data.txt"))
    };
}

#[test]
fn indirect() {
    assert_eq!(1 + 1, 2);
}
