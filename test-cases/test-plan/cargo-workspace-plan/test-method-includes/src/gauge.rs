pub struct Gauge;

impl Gauge {
    #[cfg(test)]
    fn limit() -> u8 {
        include!("../tests/support/limits.rs");
        LIMIT
    }
}
