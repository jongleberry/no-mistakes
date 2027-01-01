pub mod audit;

pub struct Record(pub String);

impl Record {
    pub fn open() -> Self {
        Self(String::new())
    }
    pub(crate) fn empty() -> Self {
        Self::open()
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    fn inspect(&self) -> &str {
        &self.0
    }
}

pub trait Validate {
    fn valid(&self) -> bool;
}

impl Validate for Record {
    fn valid(&self) -> bool {
        !self.0.is_empty()
    }
}

pub trait Approval {
    fn approved(&self) -> bool;
}

pub fn pending() -> Option<&'static dyn Approval> {
    None
}
