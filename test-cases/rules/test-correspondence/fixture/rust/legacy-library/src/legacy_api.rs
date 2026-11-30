pub const VALUE: u8 = 1;

#[cfg(test)]
mod tests {
    #[test]
    fn reads_library() {
        assert_eq!(crate::VALUE, 1);
    }
}
