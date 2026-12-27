use crate::record::Record;

type Local = Record;

pub fn start() -> Record {
    Record::open()
}
pub fn blank() -> Record {
    Local::empty()
}
