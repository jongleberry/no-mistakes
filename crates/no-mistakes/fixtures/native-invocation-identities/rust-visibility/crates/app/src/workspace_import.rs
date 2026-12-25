pub fn starts_the_module() -> u8 {
    use engine::engine;
    engine::start()
}

pub fn starts_the_crate() -> u8 {
    engine::start()
}
