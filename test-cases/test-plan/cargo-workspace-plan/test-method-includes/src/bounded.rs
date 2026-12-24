pub trait Bounded {
    #[cfg(test)]
    fn bound() -> u8 {
        include!("../tests/support/bounds.rs");
        BOUND
    }
}
