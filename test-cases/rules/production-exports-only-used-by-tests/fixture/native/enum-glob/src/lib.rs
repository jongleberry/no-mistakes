use self::Tone::*;

pub enum Mode {
    Light,
    Dark,
}

enum Tone {
    Warm,
    Cool,
}

pub fn label(dark: bool) -> &'static str {
    use self::Mode::*;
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

pub struct Light;
pub struct Control;

enum Alternative {
    Control,
}

fn conditional() {
    #[cfg(unix)]
    use self::Alternative::*;
    let _ = Control;
}

pub struct Night;

enum Phase {
    Day,
    #[cfg(test)]
    Night,
}

fn phase() {
    use self::Phase::*;
    let _ = Day;
    #[cfg(test)]
    let _: Phase = Night;
}
