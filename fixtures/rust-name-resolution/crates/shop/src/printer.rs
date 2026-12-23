use crate::native::open_port;

pub fn connect() -> u32 {
    unsafe { open_port(1) }
}
