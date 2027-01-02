#[test]
fn nested() {
    use counter_kit as kit;
    if true {
        kit::nested::value();
    }
}
