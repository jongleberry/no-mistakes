mod reexport {
    pub use external_unknown::prelude as ext;
    pub use ext::*;
}

#[reexport::my_test]
#[ignore]
fn ignored_through_reexported_external_glob() {}
