pub fn alpha_val() -> i32 {
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha_works() {
        assert_eq!(alpha_val(), 1);
    }
}
