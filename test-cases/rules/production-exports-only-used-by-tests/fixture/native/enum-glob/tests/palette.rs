#[test]
fn reads_label() {
    let _ = palette::Mode::Dark;
    assert_eq!(palette::label(true), "moon");
}
