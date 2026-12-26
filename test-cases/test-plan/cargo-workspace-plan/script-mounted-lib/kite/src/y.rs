pub fn included_value() -> i32 {
    2
}
#[cfg(test)]
mod tests {
    #[test]
    fn inc_unit() {
        assert_eq!(super::included_value(), 2);
    }
}
