pub const VALUE: u8 = 1;

#[cfg(test)]
mod tests {
    use crate::inline_qualified::VALUE;

    #[test]
    fn inline() { assert_eq!(VALUE, 1); }
}
