pub fn value() -> u32 { 7 }

#[cfg(test)]
mod tests {
    #[test]
    fn local() { assert_eq!(super::value(), 7); }
}
