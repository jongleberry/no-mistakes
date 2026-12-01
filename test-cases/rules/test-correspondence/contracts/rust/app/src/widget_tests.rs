#[test]
fn reaches_widget_through_its_reexport() {
    let crate::facade::widget::Widget(value) = Default::default();
    assert_eq!(value, 0);
}
