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

pub fn let_else_cleanup(v: Option<()>) {
    let Some(run) = v else {
        crate::risky_api::run();
        return;
    };
    let _ = run;
}

pub trait TraitA {
    fn reset(&self) {
        crate::safe_api::run();
    }
}

pub trait TraitB {
    fn reset(&self) {
        crate::risky_api::run();
    }
}

pub fn reset() {}

pub fn calls_free_reset() {
    reset();
}

pub fn macro_calls() {
    assert_eq!(crate::safe_api::run(), ());
    println!("{:?}", crate::risky_api::run());
    let _ = matches!(crate::safe_api::run(), ());
    let _ = matches!(Some(()), Some(v) if crate::risky_api::run() == v);
    custom_macro!(crate::risky_api::run());
}
