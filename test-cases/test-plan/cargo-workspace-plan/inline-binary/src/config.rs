pub fn code() -> i32 {
    base() + 1
}

fn base() -> i32 {
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn is_positive() {
        assert!(super::base() > 0);
    }
}
