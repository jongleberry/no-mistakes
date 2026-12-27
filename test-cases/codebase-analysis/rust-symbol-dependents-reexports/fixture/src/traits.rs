pub trait Describe {
    fn describe(&self) -> u32 {
        1
    }
}

impl Describe for crate::record::Record {}
