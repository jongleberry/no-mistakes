use crate::safe_api::run as dup_fn;

pub struct Wrapper {
    pub client: (),
}

impl Wrapper {
    pub fn send(&self) {}
}

pub fn let_destructure(w: Wrapper) {
    let Wrapper { client }: Wrapper = w;
    client.send();
}

pub fn param_destructure(Wrapper { client }: Wrapper) {
    client.send();
}

pub fn closure_destructure() {
    let f = |Wrapper { client }: Wrapper| {
        client.send();
    };
    let _ = f;
}

pub fn whole_value_mut(w: Wrapper) {
    let mut whole: Wrapper = w;
    whole.send();
}

#[cfg(feature = "a")]
pub fn dup_fn() {}

#[cfg(not(feature = "a"))]
pub fn dup_fn() {}

pub fn call_ambiguous_dup() {
    dup_fn();
}

pub fn sibling_block_local_fns(flag: bool) {
    if flag {
        fn helper() {
            crate::safe_api::run();
        }
        helper();
    } else {
        fn helper() {
            crate::risky_api::run();
        }
        helper();
    }
}
