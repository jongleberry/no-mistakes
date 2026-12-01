#[path = "../../shared/from_internal.rs"]
pub mod api;

#[cfg(test)]
const LOCAL: u8 = 1;

#[cfg(test)]
mod tests {
    #[test]
    fn reads_parent_constant() {
        assert_eq!(super::LOCAL, 1);
    }
}
