use crate::forbidden::forbidden as Some;

fn Ok() {}

pub fn check() {
    Ok();
    Some();
    Vec::new();
    std::run();
    serde_json::to_string();
    local::send();
    patched::send();
}

struct Vec;
impl Vec {
    fn new() {}
}

mod std {
    pub fn run() {}
}

mod serde_json {
    pub fn to_string() {}
}
