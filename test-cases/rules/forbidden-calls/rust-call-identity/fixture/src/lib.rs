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
    let _ = std::process::Command::new("echo");
    let _ = core::mem::size_of::<usize>();
    let _ = alloc::string::String::new();
    let _ = proc_macro::TokenStream::new();
    let _ = serde_json::to_string(&42);
    let _: Result<(), ()> = Ok(());
    let _: Result<(), ()> = Err(());
    let _ = Some(42);
    let _: Vec<u8> = Vec::new();
    let _ = Box::new(42);
    let _ = String::new();
}

pub trait DynamicCall {
    fn run(&self);
}

pub fn same_name_entry() {
    clean::forbidden();
}

extern crate alloc;
extern crate proc_macro;
mod shadow;

pub fn extension_entry(value: Vec<u8>) {
    use extension::Custom;
    let _: Vec<u8> = Vec::new();
    value.new();
    let _: extension::Local = std::default::Default::default();
    let _ = String::from(extension::Local);
    let _ = std::string::String::from(extension::Local);
    let _: String = std::convert::From::from(extension::Local);
}

mod extension;
