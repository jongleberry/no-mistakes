use crate::*;

pub fn prod_entry() -> i32 {
    glob_prod_and_test() + glob_prod_only()
}

#[test]
fn test_uses_glob() {
    let _ = glob_test_only() + glob_prod_and_test();
}
