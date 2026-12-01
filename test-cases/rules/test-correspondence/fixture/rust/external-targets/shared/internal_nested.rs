pub const VALUE: u8 = 1;

#[cfg(test)]
mod tests {
    #[test]
    fn reads_the_nested_module_value() {
        assert_eq!(super::VALUE, 1);
    }
}
