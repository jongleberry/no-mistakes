mod marker;
#[path = "nested/next.rs"]
mod deeper;

use self::marker::case;
use super::marker::parent as parent_case;

#[case]
#[ignore]
fn local_skip() {}

#[parent_case]
#[ignore]
fn parent_skip() {}

#[case]
fn local_clean() {}

#[parent_case]
fn parent_clean() {}
