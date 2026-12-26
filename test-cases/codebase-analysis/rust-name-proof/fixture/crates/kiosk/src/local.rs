use crate::config::Config;

struct Tray;

impl Tray {
    fn cap() -> u32 {
        1
    }
}

pub fn local(_config: Config) {
    println!("{}", dbg!(Tray::cap()));
}
