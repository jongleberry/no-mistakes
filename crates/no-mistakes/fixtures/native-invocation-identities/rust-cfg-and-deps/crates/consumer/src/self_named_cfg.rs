pub fn calls_cfg_module_via_self_import() -> u8 {
    use router::router;
    router::dispatch()
}

pub fn calls_crate_root_without_import() -> u8 {
    router::dispatch()
}
