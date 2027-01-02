const MARKER: usize = 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads() {
        let data = include_bytes!("../src/bytes.sql");
        assert!(data.len() >= MARKER);
    }
}
