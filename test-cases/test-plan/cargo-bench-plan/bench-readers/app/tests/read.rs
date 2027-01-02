#[test]
fn read() {
    let _ = include_bytes!("../benches/input.rs");
    let _ = include_str!("../benches/chain.rs");
    let _ = include_str!("../benches/opaque.rs");
}

include!("../benches/helper.rs");
