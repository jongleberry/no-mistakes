use crate::entry::Entry;

type Row = Entry;

impl Row {
    pub fn load(text: String) -> Self {
        Self(text)
    }
    pub(crate) fn internal_new() -> Self {
        Self::empty()
    }
}
