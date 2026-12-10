use std::cell::RefCell;
use std::path::{Path, PathBuf};

thread_local! {
    static TOP_LEVEL_RETURN_PATH: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

struct Restore(Option<PathBuf>);

impl Drop for Restore {
    fn drop(&mut self) {
        TOP_LEVEL_RETURN_PATH.replace(self.0.take());
    }
}

pub(super) fn allows_top_level_return(path: &Path) -> bool {
    TOP_LEVEL_RETURN_PATH.with(|current| current.borrow().as_deref() == Some(path))
}

#[doc(hidden)]
pub fn with_top_level_return<T>(path: &Path, run: impl FnOnce() -> T) -> T {
    let _restore = Restore(TOP_LEVEL_RETURN_PATH.replace(Some(path.to_path_buf())));
    run()
}
