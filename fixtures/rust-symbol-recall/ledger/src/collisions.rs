pub const STEP: u64 = 4;

pub struct Scale;

impl Scale {
    #[allow(non_snake_case, reason = "the method must collide with the constant pattern")]
    pub fn STEP() -> u64 {
        1
    }
}
