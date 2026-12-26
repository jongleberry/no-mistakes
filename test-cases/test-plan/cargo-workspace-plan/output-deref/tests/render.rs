use std::fmt::Write;

#[test]
fn rendered() {
    let mut writer = subject::types::Writer(String::new());
    std::write!(&mut writer, "data").unwrap();
}
