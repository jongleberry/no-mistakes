mod kit {
    pub mod count {
        pub fn value() {}
    }
}
#[test]
fn outside() {
    {
        use counter_kit as kit;
        kit::other::other();
    }
    kit::count::value();
}
