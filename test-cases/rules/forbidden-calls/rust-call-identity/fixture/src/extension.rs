pub trait Custom {
    fn new(&self);
}

impl Custom for Vec<u8> {
    fn new(&self) {
        crate::forbidden::forbidden();
    }
}

pub struct Local;

impl Default for Local {
    fn default() -> Self {
        crate::forbidden::forbidden();
        Self
    }
}

impl From<Local> for String {
    fn from(_: Local) -> Self {
        crate::forbidden::forbidden();
        String::new()
    }
}
