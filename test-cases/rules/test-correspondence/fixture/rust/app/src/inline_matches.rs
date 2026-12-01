fn value() -> Option<u8> { Some(1) }

#[cfg(test)]
mod tests {
    #[test]
    fn matches_subject() { assert!(matches!(super::value(), Some(_))); }
}
