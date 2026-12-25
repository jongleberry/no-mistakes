pub mod helper;

include!(concat!(env!("PARTS"), "/part.rs"));

pub mod relay;

pub fn start() {
    decl();
    called();
}
