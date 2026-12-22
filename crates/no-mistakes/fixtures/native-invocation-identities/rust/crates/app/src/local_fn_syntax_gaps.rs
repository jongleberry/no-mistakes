use crate::{risky_api, safe_api};

pub fn nested_local_gap_host(flag: bool) {
    if flag {
        fn outer_local() {
            fn broken_leaf() {
                safe_api::run();
                let _ = (1 + );
            }
            fn healthy_leaf() {
                risky_api::run();
            }
            broken_leaf();
            healthy_leaf();
        }
        outer_local();
    }
}

pub fn sibling_local_gap_host(flag: bool) {
    if flag {
        fn helper() {
            safe_api::run();
            let _ = (1 + );
        }
        helper();
    } else {
        fn helper() {
            risky_api::run();
        }
        helper();
    }
}

pub fn closure_in_local_gap_host(flag: bool) {
    if flag {
        fn helper() {
            safe_api::run();
            let cb = || {
                let _ = (1 + );
            };
            cb();
        }
        helper();
    } else {
        fn helper() {
            risky_api::run();
        }
        helper();
    }
}

pub struct MethodLocalGapHost;

impl MethodLocalGapHost {
    pub fn run(&self, flag: bool) {
        if flag {
            fn helper() {
                safe_api::run();
                let _ = (1 + );
            }
            helper();
        } else {
            fn helper() {
                risky_api::run();
            }
            helper();
        }
    }
}

pub fn unnameable_local_gap_host() {
    fn () {
        safe_api::run();
    }
    fn healthy_after_unnameable() {
        risky_api::run();
    }
    healthy_after_unnameable();
}
