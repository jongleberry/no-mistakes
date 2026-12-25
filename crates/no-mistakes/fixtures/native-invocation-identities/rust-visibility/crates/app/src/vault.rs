mod door;

pub mod hall {
    pub fn enters() -> u8 {
        use super::door::*;
        open() + unlock()
    }
}
