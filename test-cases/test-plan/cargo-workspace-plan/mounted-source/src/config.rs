pub fn code() -> i32 {
    2
}

#[cfg(test)]
mod tests {
    #[test]
    fn is_two() {
        assert_eq!(super::code(), 2);
    }
}
