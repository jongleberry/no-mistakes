#![no_std]
extern crate replacement as std;

#[test]
fn indirect() {
    assert!(::std::cfg!(feature = "demo"));
}
