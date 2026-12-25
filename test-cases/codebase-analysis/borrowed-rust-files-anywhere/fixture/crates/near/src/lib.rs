pub mod nearby;

include!(env!("GENERATED"));

pub fn near() {
    nearby::close();
}
