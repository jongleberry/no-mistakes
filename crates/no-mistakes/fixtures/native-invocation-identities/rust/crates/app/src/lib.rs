pub mod risky_api;
pub mod safe_api;
pub mod syntax_gaps;

use crate::risky_api::run as risky_alias;

pub fn same_name_and_aliases() {
    safe_api::run();
    risky_alias();
    std::process::Command::new("echo");
}

pub fn repeated_calls() {
    risky_alias(); risky_alias();
}

pub fn receiver_safe() {
    let client = safe_api::Client::new();
    client.send();
}

pub fn receiver_risky() {
    let client = risky_api::Client::new();
    client.send();
}

pub fn shadowed_call(risky_alias: fn()) {
    risky_alias();
    fn local_helper() {}
    local_helper();
}

pub fn non_call_references() {
    let _fn_ref = risky_api::run;
    let _alias_ref = risky_alias;
    let _method_ref = risky_api::Client::send;
}
