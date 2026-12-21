mod bin_shared;
mod shared;
mod helper;
include!("fragment.rs");
const _: &str = include_str!("unrelated.rs");

use gen_alias::emit_table;

fn main() {
    let _ = emit_table();
}
