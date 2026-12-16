#[test]
fn indirect() {
    {
        let _ = include_str!("unrelated.txt");
        let _ = include_bytes!("unrelated.txt");
    }
    use subject_macros::{self as macros, *};
    let _ = macros::marker();
}
