pub mod cargo_deps;
pub mod fallback;
pub mod inline_cfg;
pub mod other_impl;
pub mod private_cfg_glob;
pub mod self_named_cfg;
pub mod shared_glob_cfg;
pub mod shared_impl;
pub mod type_self_import;
pub mod unix_impl;

pub fn local_entry() -> u8 {
    99
}
