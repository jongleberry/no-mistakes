use super::{case as verify};

#[verify]
#[ignore]
fn needs_parent() {}

#[test]
#[ignore]
fn independent() {}

#[test]
fn runs() {}

#[verify]
fn enabled() {}
