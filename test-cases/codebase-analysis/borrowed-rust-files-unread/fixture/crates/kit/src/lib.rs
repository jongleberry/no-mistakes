pub mod known {
    pub mod part;
}

pub struct Kit;

pub fn open() {
    known::part::called();
}
