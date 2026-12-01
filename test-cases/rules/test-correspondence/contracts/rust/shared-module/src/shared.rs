use super::VALUE;

pub const CURRENT: u8 = VALUE;

#[cfg(test)]
mod checks {
    #[test]
    fn uses_an_ancestor_without_proving_the_shared_module() {
        assert!(super::super::VALUE > 0);
        assert_eq!(crate::ROOT, 1);
    }

}
