use crate::{risky_api, safe_api};

pub fn broken_top_sig(x: ) {
    safe_api::run();
}

pub fn sibling_after_top_sig() {
    risky_api::run();
}
