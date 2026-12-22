use crate::risky_api::run;

pub struct BoxedCb {
    pub run: fn(),
}

pub fn shadow_let(cb: fn()) {
    let run = cb;
    run();
}

pub fn shadow_param(run: fn()) {
    run();
}

pub fn shadow_closure() {
    let _ = |run: fn()| run();
}

pub fn shadow_if_let(opt: Option<fn()>) {
    if let Some(run) = opt {
        run();
    }
}

pub fn shadow_while_let(opt: Option<fn()>) {
    while let Some(run) = opt {
        run();
        break;
    }
}

pub fn shadow_match(opt: Option<fn()>) {
    match opt {
        Some(run) => run(),
        None => {}
    }
}

pub fn shadow_for(items: Vec<fn()>) {
    for run in items {
        run();
    }
}

pub fn shadow_struct_pattern(b: BoxedCb) {
    let BoxedCb { run } = b;
    run();
}

pub fn shadow_tuple_pattern(pair: (fn(), usize)) {
    let (run, _) = pair;
    run();
}

pub fn shadow_captured_pattern(opt: Option<fn()>) {
    if let run @ Some(_) = opt {
        run();
    }
}
