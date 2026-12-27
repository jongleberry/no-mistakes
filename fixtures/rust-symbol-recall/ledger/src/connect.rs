use crate::backend::Storage;

pub fn connect() -> Storage {
    Storage::open()
}
