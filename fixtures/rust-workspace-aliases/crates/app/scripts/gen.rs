mod bin_shared;
mod shared;
mod helper;

use gen_alias::emit_table;

fn main() {
    let _ = emit_table();
}
