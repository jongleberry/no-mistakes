pub const VALUE: u8 = 1;

#[cfg(test)]
mod tests {
    #[test]
    fn owns_library() { assert_eq!(super::VALUE, 1); }
}
