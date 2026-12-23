#[repr(C)]
pub union Reading {
    pub raw: u32,
    pub parts: [u8; 4],
}

unsafe extern "C" {
    pub static drawer_count: u32;
    pub fn open_port(port: u32) -> u32;
}
