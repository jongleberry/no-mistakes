use crate::aliases::Handle;

pub fn make() -> Handle {
    Handle::internal_new()
}

pub fn public_make() -> Handle {
    Handle::new()
}
