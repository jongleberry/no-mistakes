const MARKER: usize = 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads() {
        let data = include_str!("../src/str.sql");
        assert!(data.len() >= MARKER);
    }
}
