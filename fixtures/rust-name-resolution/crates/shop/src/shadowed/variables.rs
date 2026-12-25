use crate::shadowed::*;

pub fn by_let() -> u64 {
    let clamp = |value: u64| value;
    clamp(1)
}

pub fn by_parameter(clamp: fn(u64) -> u64) -> u64 {
    clamp(1)
}

pub fn by_closure() -> u64 {
    let run = |clamp: fn(u64) -> u64| clamp(1);
    run(|value| value)
}

pub fn by_match(option: Option<fn(u64) -> u64>) -> u64 {
    match option {
        Some(clamp) => clamp(1),
        None => 0,
    }
}

pub fn by_if_let(option: Option<fn(u64) -> u64>) -> u64 {
    if let Some(clamp) = option {
        return clamp(1);
    }
    0
}

pub fn by_while_let(mut options: Vec<fn(u64) -> u64>) {
    while let Some(clamp) = options.pop() {
        clamp(1);
    }
}

pub fn by_for(options: Vec<fn(u64) -> u64>) {
    for clamp in options {
        clamp(1);
    }
}
