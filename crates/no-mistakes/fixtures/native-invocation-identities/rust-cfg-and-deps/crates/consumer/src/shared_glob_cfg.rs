#[cfg(feature = "alt")]
#[path = "shared_glob_cfg/alt_a.rs"]
mod alt;
#[cfg(not(feature = "alt"))]
#[path = "shared_glob_cfg/alt_b.rs"]
mod alt;

#[cfg(feature = "alt")]
#[path = "shared_glob_cfg/alt_diff_a.rs"]
mod alt_diff;
#[cfg(not(feature = "alt"))]
#[path = "shared_glob_cfg/alt_diff_b.rs"]
mod alt_diff;

mod leaf;
mod mid;

pub fn calls_through_shared_nested_glob() -> u8 {
    alt::chime()
}

pub fn calls_sub_glob_through_shared_nested_glob() -> u8 {
    use alt::sub::*;
    chime()
}

pub fn calls_diverging_cfg_pair() -> u8 {
    alt_diff::chime()
}

mod reexport_hub {
    pub use super::leaf as leaf_alias;
}

pub fn read_reexported_child_glob() -> u8 {
    use reexport_hub::leaf_alias::sub::*;
    chime()
}
