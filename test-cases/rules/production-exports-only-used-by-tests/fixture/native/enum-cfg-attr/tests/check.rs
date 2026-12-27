#[test]
fn reads_flag() {
    assert!(!palette::enabled());
}

#[test]
fn reads_exports() {
    let _ = palette::Conditional;
    let _ = palette::Always;
}
