#[test]
fn verify_diamond_and_cycle() {
    assert_eq!(rust_glob_diamond_chain::consumer::use_diamond_and_cycle(), 4);
    assert_eq!(rust_glob_diamond_chain::leaf::prod_used(), 1);
    assert_eq!(rust_glob_diamond_chain::leaf::test_only(), 2);
    assert_eq!(rust_glob_diamond_chain::cyc_b::cyc_prod(), 3);
    assert_eq!(rust_glob_diamond_chain::cyc_b::cyc_test_only(), 4);
}
