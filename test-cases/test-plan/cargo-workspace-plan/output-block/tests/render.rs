#[test]
fn rendered() {
    mod core {
        pub use subject::println;
    }
    let _ = core::println!("data");
}
