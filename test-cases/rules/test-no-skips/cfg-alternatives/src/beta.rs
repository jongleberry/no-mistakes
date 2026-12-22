#[case]
#[ignore]
fn unrelated() {}

#[crate::first::case]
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
