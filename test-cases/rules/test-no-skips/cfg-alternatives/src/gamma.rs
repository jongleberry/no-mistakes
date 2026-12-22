#[case]
#[ignore]
fn unrelated() {}

#[crate::second::case]
#[ignore]
fn unrelated_qualified() {}

#[self::case]
#[ignore]
fn unrelated_self() {}

mod nested {
    #[super::case]
    #[ignore]
    fn unrelated_parent() {}
}
