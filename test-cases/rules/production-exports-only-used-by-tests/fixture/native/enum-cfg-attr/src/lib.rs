enum Mode {
    #[cfg_attr(unix, allow(dead_code))]
    Light,
    Dark,
}

pub fn enabled() -> bool {
    use self::Mode::*;
    matches!(Light, Dark)
}

pub struct Conditional;
pub struct Always;

enum Choice {
    #[cfg_attr(unix, cfg(test))]
    Conditional,
    Always,
}

fn choose() {
    use self::Choice::*;
    let _ = Conditional;
    let _ = Always;
}
