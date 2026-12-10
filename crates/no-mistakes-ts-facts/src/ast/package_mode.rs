use std::cell::RefCell;
use std::path::{Path, PathBuf};

thread_local! {
    static COMMONJS_PATH: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

struct Restore(Option<PathBuf>);

impl Drop for Restore {
    fn drop(&mut self) {
        COMMONJS_PATH.replace(self.0.take());
    }
}

pub(super) fn is_commonjs(path: &Path) -> bool {
    COMMONJS_PATH.with(|current| current.borrow().as_deref() == Some(path))
}

#[doc(hidden)]
pub fn with_commonjs_path<T>(path: &Path, run: impl FnOnce() -> T) -> T {
    let _restore = Restore(COMMONJS_PATH.replace(Some(path.to_path_buf())));
    run()
}
