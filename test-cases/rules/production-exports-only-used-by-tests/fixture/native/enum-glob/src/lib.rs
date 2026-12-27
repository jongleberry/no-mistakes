use self::{Mode::*, Tone::*};

enum Mode {
    Light,
    Dark,
}

enum Tone {
    Warm,
    Cool,
}

pub fn label(dark: bool) -> &'static str {
    let mode = if dark { Dark } else { Light };
    let tone = match mode {
        Light => Warm,
        Dark => Cool,
    };
    match tone {
        Warm => "sun",
        Cool => "moon",
    }
}
