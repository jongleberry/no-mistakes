#![no_implicit_prelude]
extern crate std;
extern crate subject;

mod core {
    pub use crate::subject::*;
}

use core::*;

#[test]
fn rendered() {
    let _ = println!("data");
}
