use crate::fallback::*;

pub fn enum_glob_through_fn_self_import() -> u8 {
    use codec::codec;
    use codec::Mode::*;
    let _ = codec;
    let _ = Fast;
    ping()
}

pub fn mod_glob_through_fn_self_import() -> u8 {
    use codec::codec;
    use codec::helpers::*;
    let _ = codec;
    encode()
}

pub fn mod_glob_through_mod_self_import() -> u8 {
    use nested_mod::nested_mod;
    use nested_mod::helpers::*;
    encode()
}
