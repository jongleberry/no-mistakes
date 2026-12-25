mod disk_posix;
include!("storage_included.rs");

pub fn free_space() -> u32 {
    disk::free()
}
