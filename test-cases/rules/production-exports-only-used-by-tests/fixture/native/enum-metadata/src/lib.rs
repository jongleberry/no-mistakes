pub fn ctl() {}

#[cfg_attr(unix, allow(dead_code), doc = "Mode", non_exhaustive, repr(u8), must_use)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(rename_all = "lowercase"))]
enum M {
    Light,
    Dark,
}

fn m() {
    use self::M::*;
    let _ = Light;
    let _ = Dark;
}

pub struct Marker;
pub fn run() {}

#[cfg_attr(unix, allow(dead_code))]
mod nested {
    #[cfg_attr(unix, cfg_attr(debug_assertions, derive(Clone)))]
    enum Mode {
        Light,
    }

    #[cfg_attr(unix, must_use)]
    fn read() -> bool {
        use self::Mode::*;
        let _ = Light;
        true
    }
}

fn shadow() {
    #[cfg_attr(unix, derive(Clone))]
    struct Marker;
    #[cfg_attr(unix, allow(dead_code))]
    fn run() {}
    let _ = Marker;
    run();
}
