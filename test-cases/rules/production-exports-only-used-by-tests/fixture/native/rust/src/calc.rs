pub fn test_only_helper() -> i32 {
    1
}

pub(crate) fn crate_test_only() -> i32 {
    2
}

pub fn reexported_test_only() -> i32 {
    3
}

pub fn reexported_prod() -> i32 {
    4
}

pub fn prod_used() -> i32 {
    used_in_file_only() + private_helper()
}

pub fn used_in_file_only() -> i32 {
    5
}

pub fn platform_hook() -> i32 {
    6
}

// no-mistakes-disable-next-line production-exports-only-used-by-tests -- intentional test seam
pub fn suppressed_seam() -> i32 {
    7
}

pub fn unused_everywhere() -> i32 {
    8
}

fn private_helper() -> i32 {
    9
}
