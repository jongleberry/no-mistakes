use crate::entry::Entry;

pub fn fresh() -> Entry {
    <Entry>::empty()
}
pub fn restart() -> Entry {
    Entry::open()
}
