use crate::record::Record;

pub fn restore(text: String) -> Record {
    Record::load(text)
}
pub fn create() -> Record {
    Record::internal_new()
}
