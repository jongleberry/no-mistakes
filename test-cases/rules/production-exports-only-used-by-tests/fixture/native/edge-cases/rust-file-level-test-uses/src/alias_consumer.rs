use crate::inner;

pub fn prod_entry() -> i32 {
    inner::alias_prod_and_test() + inner::alias_prod_only()
}

#[test]
fn test_uses_alias() {
    let _ = inner::alias_test_only() + inner::alias_prod_and_test();
}
