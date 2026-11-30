pub const VALUE: u8 = 1;

#[cfg(test)]
mod tests {
    #[test]
    fn reads_the_benchmark_root() {
        assert_eq!(crate::VALUE, 1);
    }
}
