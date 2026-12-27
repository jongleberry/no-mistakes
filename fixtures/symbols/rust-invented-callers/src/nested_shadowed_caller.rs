macro_rules! println {
    (call $f:path) => {
        $f(b"hi") == 0
    };
}

pub fn render_nested_shadowed() {
    assert!(println!(call crate::codec::quote));
}
