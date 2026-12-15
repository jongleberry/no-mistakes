mod external;
pub mod outer;

pub fn value() -> u32 { 1 }

#[cfg(test)]
mod tests {
    #[test]
    fn inline_case() { assert_eq!(super::value(), 1); }
}
