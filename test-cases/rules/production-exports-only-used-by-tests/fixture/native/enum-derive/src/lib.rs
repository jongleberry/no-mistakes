pub fn ctl() {}

#[derive(Clone)]
enum M {
    Light,
    Dark,
}

fn m() {
    use self::M::*;
    let _ = Light;
    let _ = Dark;
}
