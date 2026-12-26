use super::*;

mod support;

pub fn runs_path_loaded_child() -> u8 {
    support::probe()
}

#[test]
fn runs_helper() {
    assert_eq!(helper(), 1);
    assert_eq!(runs_path_loaded_child(), 1);
}
