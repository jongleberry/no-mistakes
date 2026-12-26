mod clean;
mod forbidden;
mod helpers;

pub fn entry() {
    forbidden::forbidden();
    helpers::forwarded();
}

pub fn suppressed_entry() {
    // no-mistakes-disable-next-line forbidden-calls
    forbidden::forbidden();
}

pub fn unknown_entry(value: &dyn DynamicCall) {
    value.run();
}

pub trait DynamicCall {
    fn run(&self);
}

pub fn same_name_entry() {
    clean::forbidden();
}
