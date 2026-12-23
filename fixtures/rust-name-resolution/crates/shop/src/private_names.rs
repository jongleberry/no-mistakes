// A glob does not import a private item of an unrelated module.
use crate::catalog::*;

fn reads_a_name_the_glob_cannot_import() -> u64 {
    hidden_rate()
}
