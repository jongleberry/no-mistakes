pub mod inline;
pub mod sibling;
pub mod child;
pub mod scenario;
pub mod wrong;
pub mod uncovered;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn includes_child() { assert_eq!(child::VALUE, 1); }
}
