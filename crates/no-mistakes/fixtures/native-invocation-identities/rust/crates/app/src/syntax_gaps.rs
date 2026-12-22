pub fn broken_unrelated() {
    let x = ;
}

pub fn healthy_after_broken() {
    crate::risky_api::run();
}

pub fn broken_relevant() {
    crate::risky_api::run( ;
}
