#[test]
fn a_sleep_takes_time() {
    assert!(engine::sleep::shortest() > 0);
}
