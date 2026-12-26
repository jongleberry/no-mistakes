pub fn calls_registry_http() {
    let _ = wire_http::Request::new();
}

pub fn calls_workspace_registry_http() {
    let _ = ws_http::Request::new();
}

pub fn calls_unrenamed_ledger() -> u8 {
    ledger::record()
}

pub fn calls_cfg_target_dep() -> u8 {
    clock_dep::tick()
}

pub fn calls_renamed_local_ledger() -> u8 {
    bookkeeping::record()
}

pub fn calls_workspace_local_ledger() -> u8 {
    ws_ledger::record()
}

pub fn calls_glob_renamed_local_ledger() -> u8 {
    use bookkeeping::*;
    record()
}

pub fn calls_glob_registry_http() {
    use wire_http::*;
    let _ = Request::new();
}

pub fn calls_unrenamed_custom_lib_name() -> u8 {
    alias_api::ping_api()
}

pub fn calls_renamed_custom_lib_name() -> u8 {
    renamed_api::ping_api()
}

pub fn calls_pkg_name_not_exposed() -> u8 {
    alias_lib_pkg::ping_api()
}

pub fn calls_patched_registry_dep() -> u8 {
    patched_svc::run()
}

mod shadow_http {
    pub fn wire_http() -> u8 {
        77
    }
}

pub fn calls_glob_fn_named_like_external_dep() -> u8 {
    use shadow_http::*;
    wire_http()
}

mod shadow_http_mod {
    pub mod wire_http {
        pub fn run() -> u8 {
            66
        }
        pub mod sub {
            pub fn run_sub() -> u8 {
                67
            }
        }
    }
}

pub fn calls_glob_mod_named_like_external_dep() -> u8 {
    use shadow_http_mod::*;
    wire_http::run()
}

pub fn calls_glob_mod_type_path_named_like_external_dep() -> u8 {
    use shadow_http_mod::*;
    use wire_http::sub::*;
    run_sub()
}

pub fn calls_local_dep_beside_external_glob() -> u8 {
    use wire_http::*;
    bookkeeping::record()
}
