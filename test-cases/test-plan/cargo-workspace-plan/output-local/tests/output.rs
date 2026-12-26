macro_rules! println {
    () => { subject::value() };
}

#[test]
fn shadow() {
    println!();
}
