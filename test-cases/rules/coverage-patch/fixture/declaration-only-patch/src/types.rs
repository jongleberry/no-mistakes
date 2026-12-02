use std::fmt::Debug;

#[allow(dead_code)]
pub struct Old;

pub struct NewStruct {
    pub value: u32,
}

pub enum Kind {
    A,
    B,
}

pub type Alias = NewStruct;

pub trait Contract {
    type Output;
    const LIMIT: usize;
    fn check(&self) -> Self::Output;
}

mod decl_only_inline {
    use super::Alias;
    pub type Inner = Alias;
}
