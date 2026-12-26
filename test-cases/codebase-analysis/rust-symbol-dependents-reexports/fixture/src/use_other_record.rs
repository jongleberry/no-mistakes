use crate::other_record::Record;

pub fn start_other() -> Record {
    let _ = Record::open_both();
    Record::open()
}
