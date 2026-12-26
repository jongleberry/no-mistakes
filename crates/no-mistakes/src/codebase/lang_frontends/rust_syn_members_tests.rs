use super::file_exports_indexed;

fn is_complete(src: &str) -> bool {
    let file = syn::parse_file(src).expect("valid rust fixture source");
    file_exports_indexed(&file)
}

#[test]
fn doc_attrs_and_private_use_stay_complete() {
    for src in [
        "//! Module docs.\n/// Item docs.\n#[doc = \"x\"]\n#[doc(hidden)]\npub fn f() {}\n",
        "use crate::helper::Helper;\nuse crate::helper::*;\nuse crate::helper::{A, B};\n/// Doc on private use.\nuse crate::helper::C;\n",
        "pub struct S;\npub type T = S;\npub const C: u8 = 1;\npub static G: u8 = 2;\n",
        "pub mod empty;\npub mod inline { /// Nested.\n pub fn inner() {} }\n",
        "pub struct S;\n/// Inherent impl.\nimpl S {\n /// Const.\n pub const K: u8 = 1;\n /// Type.\n pub type V = u8;\n /// Fn.\n pub fn f(&self) {}\n}\n",
        "pub enum Never {}\npub trait Marker {}\nenum Local { Hidden }\ntrait LocalTrait { fn internal(&self); }\n",
    ] {
        assert!(is_complete(src), "expected complete:\n{src}");
    }
}

#[test]
fn non_doc_attrs_pub_use_and_public_members_stay_incomplete() {
    for src in [
        "#![allow(dead_code)]\npub fn f() {}\n",
        "#[allow(dead_code)]\npub fn f() {}\n",
        "#[allow(dead_code)]\nuse crate::helper::Helper;\n",
        "pub use crate::helper::Helper;\n",
        "pub(crate) use crate::helper::Helper;\n",
        "pub struct S;\nimpl S {\n #[allow(dead_code)]\n pub fn f(&self) {}\n}\n",
        "pub struct S;\nimpl S {\n gen!();\n}\n",
        "pub struct S;\ntrait T {}\nimpl T for S {}\n",
        "pub enum Tone { Warm }\n",
        "pub trait Paint { fn apply(&self); }\n",
        "pub trait Paint { type Output; }\n",
        "pub trait Paint { const KIND: u8; }\n",
        "pub union U { a: u8 }\n",
    ] {
        assert!(!is_complete(src), "expected incomplete:\n{src}");
    }
}
