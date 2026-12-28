pub fn ctl() {}

#[cfg_attr(feature = "serde", derive(Serialize))]
enum M {
    Light,
    Dark,
}

fn m() {
    use self::M::*;
    let _ = Light;
    let _ = Dark;
}
