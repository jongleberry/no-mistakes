pub struct Callbacks {
    pub run: fn(),
    pub other: fn(),
}

pub fn outer_with_nested() {
    fn run() {}
    run();
}

pub fn run() {}

pub fn other() {}

pub fn calls_module_run() {
    run();
}

pub fn pattern_shadowing(cb: Option<fn()>, cbs: Vec<fn()>, c: Callbacks) {
    if let Some(run) = cb {
        run();
    } else {
        run();
    }
    while let Some(run) = cb {
        run();
        break;
    }
    match cb {
        Some(run) => run(),
        None => run(),
    }
    for run in cbs {
        run();
    }
    let Callbacks { run, other: renamed } = c;
    run();
    renamed();
    other();
}

pub fn unrecognized_callee() {
    (crate::risky_api::run)();
}
