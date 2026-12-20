use crate::target::broken_target;

pub fn caller_fn() {
    let _ = "string_only_malformed";
    broken_target("ok");
}
