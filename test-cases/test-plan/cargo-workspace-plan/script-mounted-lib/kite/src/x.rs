#[path = "x/nested.rs"]
pub mod nested;
pub fn value() -> i32 {
    nested::count()
}
#[cfg(test)]
mod tests {
    #[test]
    fn unit() {
        assert_eq!(super::value(), 1);
    }
}
