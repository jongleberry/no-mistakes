pub use crate::traits::Describe;

pub fn show(r: &crate::record::Record) -> u32 {
    r.describe()
}
