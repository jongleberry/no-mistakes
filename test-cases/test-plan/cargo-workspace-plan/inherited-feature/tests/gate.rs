macro_rules! cfg {
    ($($tokens:tt)*) => { !include_str!("../../data").is_empty() };
}
#[path = "gate/child.rs"]
mod child;
