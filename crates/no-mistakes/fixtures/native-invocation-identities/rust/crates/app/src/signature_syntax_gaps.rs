use crate::{risky_api, safe_api};

pub struct ImplSigHost;

impl ImplSigHost {
    pub fn broken_sig(&self, x: ) {
        safe_api::run();
    }

    pub fn healthy_sibling(&self) {
        risky_api::run();
    }
}

pub trait TraitSigHost {
    fn broken_sig(&self, x: ) {
        safe_api::run();
    }

    fn healthy_sibling(&self) {
        risky_api::run();
    }
}

pub mod mod_sig_host {
    pub fn broken_sig(x: ) {
        crate::safe_api::run();
    }

    pub fn healthy_sibling() {
        crate::risky_api::run();
    }
}

pub fn nested_sig_host() {
    fn broken_nested(x: ) {
        safe_api::run();
    }

    fn healthy_nested() {
        risky_api::run();
    }

    broken_nested();
    healthy_nested();
}

pub struct ClosureMethodSigHost;

impl ClosureMethodSigHost {
    pub fn broken_closure(&self) {
        safe_api::run();
        let cb = |x: | {
            safe_api::run();
        };
        cb();
    }

    pub fn healthy_sibling(&self) {
        risky_api::run();
    }
}

pub struct BodyMethodGapHost;

impl BodyMethodGapHost {
    pub fn broken_body(&self) {
        safe_api::run();
        let _ = (1 + );
    }

    pub fn healthy_sibling(&self) {
        risky_api::run();
    }
}

pub fn healthy_top_level() {
    risky_api::run();
}
