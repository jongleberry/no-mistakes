pub fn one() -> u8 {
    1
}

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;

#[cfg(test)]
include!("../tests/support/limits.rs");

#[cfg(test)]
mod tests {
    #[test]
    fn helpers_agree() {
        assert_eq!(super::common::expected(), super::one());
        assert!(super::one() <= super::LIMIT);
    }
}
