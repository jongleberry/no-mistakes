#[path = "internal_nested.rs"]
pub mod nested;

#[cfg(test)]
const LOCAL: u8 = 1;

#[cfg(test)]
mod tests {
    #[test]
    fn reads_local_value() {
        assert_eq!(super::LOCAL, 1);
    }
}
