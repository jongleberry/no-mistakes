extern crate std as std_alias;

pub mod risky_api;
pub mod safe_api;
pub mod syntax_gaps;

use crate::risky_api::run as risky_alias;
use crate::safe_api::{self as safe_mod, run as safe_run, *};

pub struct LocalRunner;

impl LocalRunner {
    pub fn step(&self) {}

    pub fn run_all(&self, c: &safe_api::Client) {
        self.step();
        c.send();
        let literal = safe_api::Client {};
        literal.send();
        let _cb = |f: fn()| f();
        safe_mod::run();
        safe_run();
    }
}

pub mod nested {
    use crate::safe_api::{self, Client};
    pub use crate::safe_api::run as reexported_run;

    pub mod deep {
        pub fn call_super_super() {
            super::super::safe_api::run();
            super::reexported_run();
        }
    }

    pub fn call_super() {
        super::safe_api::run();
        safe_api::run();
        let c = Client::new();
        c.send();
        super::LocalRunner::step(&super::LocalRunner {});
        std_alias::process::Command::new("echo");
    }
}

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
