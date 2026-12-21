mod outer_ext {
    pub use external_unknown::*;
}

mod via_outer_ext {
    use super::outer_ext::sub::*;

    #[deep_my_test]
    #[ignore]
    fn ignored_through_forwarded_external_glob() {}
}
