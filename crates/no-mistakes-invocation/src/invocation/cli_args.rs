use std::cell::RefCell;
use std::ffi::OsString;

thread_local! {
    static ACTIVE_CLI_ARGS: RefCell<Option<Vec<OsString>>> = const { RefCell::new(None) };
}

pub fn with_cli_args<T>(args: &[String], run: impl FnOnce() -> T) -> T {
    struct Reset(Option<Vec<OsString>>);
    impl Drop for Reset {
        fn drop(&mut self) {
            ACTIVE_CLI_ARGS.with(|slot| *slot.borrow_mut() = self.0.take());
        }
    }
    let next = args.iter().map(OsString::from).collect();
    let previous = ACTIVE_CLI_ARGS.with(|slot| slot.borrow_mut().replace(next));
    let _reset = Reset(previous);
    run()
}

pub fn current_cli_args() -> Vec<OsString> {
    ACTIVE_CLI_ARGS.with(|slot| {
        slot.borrow()
            .clone()
            .unwrap_or_else(|| std::env::args_os().collect())
    })
}
