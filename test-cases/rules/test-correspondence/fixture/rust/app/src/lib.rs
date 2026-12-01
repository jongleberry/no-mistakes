pub mod inline;
pub mod inline_qualified;
pub mod directory_widget;
pub mod double_super;
pub mod nested_wrong;
#[path = "implementation.rs"]
pub mod api;
pub const ROOT: u8 = 1;
pub mod sibling;
pub mod child;
pub mod scenario;
pub mod wrong;
pub mod uncovered;

#[cfg(test)]
mod tests {
    use super::*;
    #[path = "../lib_tests.rs"]
    mod cases;
    #[test]
    fn includes_child() { assert_eq!(child::VALUE, 1); }
}

mod widget;
#[cfg(test)]
mod widget_tests;

pub mod alias;
pub use self::alias as alias_api;
mod inline_override;

mod block_scope;
