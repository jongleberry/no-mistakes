#[test]
fn reads_label() {
    let _ = palette::Mode::Dark;
    let _ = palette::Light;
    let _ = palette::Control;
    assert_eq!(palette::label(true), "moon");
}
