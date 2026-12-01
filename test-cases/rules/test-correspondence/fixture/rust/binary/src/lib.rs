pub const VALUE: u8 = 2;

#[cfg(test)]
mod tests {
    #[test]
    fn library_root() { assert_ne!(super::VALUE, 1); }
}
