pub trait Custom {
    fn new(&self);
}

impl Custom for Vec<u8> {
    fn new(&self) {
        crate::forbidden::forbidden();
    }
}
