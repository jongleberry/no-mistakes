macro_rules! println {
    (call $f:path) => {
        $f(b"hi")
    };
}

pub fn render_shadowed() {
    println!(call crate::codec::quote);
}
