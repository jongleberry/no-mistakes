pub const VALUE: u8 = 1;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inline() { assert_eq!(VALUE, 1); }
}
