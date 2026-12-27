macro_rules! custom_invoke {
    ($f:path) => {
        $f(b"hi")
    };
}

pub fn render_nested() {
    println!("{}", custom_invoke!(crate::codec::quote));
}
