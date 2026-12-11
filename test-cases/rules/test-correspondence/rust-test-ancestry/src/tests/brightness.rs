pub fn brightness() -> u8 {
    80
}

#[test]
fn measures_brightness() {
    assert_eq!(brightness(), 80);
}
