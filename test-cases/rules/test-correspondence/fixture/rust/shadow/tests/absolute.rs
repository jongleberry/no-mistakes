mod example_shadow {
    pub const LOCAL: u8 = 2;
}

#[test]
fn absolute_package() { assert_ne!(::example_shadow::VALUE, example_shadow::LOCAL); }
