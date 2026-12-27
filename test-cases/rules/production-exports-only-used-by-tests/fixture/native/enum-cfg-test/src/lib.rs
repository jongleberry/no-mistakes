pub struct Light;
pub struct Dark;
pub struct Extra;

enum Mode {
    Light,
    #[cfg(unix)]
    Dark,
    #[cfg_attr(unix, cfg(test))]
    Extra,
}

#[test]
fn check_mode() {
    use self::Mode::*;
    let _: Mode = Light;
    #[cfg(unix)]
    let _: Mode = Dark;
    let _: Mode = Extra;
}

pub struct Actual;
