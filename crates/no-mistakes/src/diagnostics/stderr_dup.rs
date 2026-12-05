#[cfg(any(unix, windows))]
use std::fs::File;
use std::io::{self, Write};

#[cfg(unix)]
pub(super) fn duplicate_stderr() -> io::Result<Box<dyn Write + Send>> {
    use std::os::fd::AsFd;
    // Duplicating the descriptor does not change its shared file status flags.
    // File writes also avoid holding Rust's global stderr mutex while blocked.
    std::io::stderr()
        .as_fd()
        .try_clone_to_owned()
        .map(|fd| Box::new(File::from(fd)) as Box<dyn Write + Send>)
}

#[cfg(windows)]
pub(super) fn duplicate_stderr() -> io::Result<Box<dyn Write + Send>> {
    use std::os::windows::io::AsHandle;
    std::io::stderr()
        .as_handle()
        .try_clone_to_owned()
        .map(|handle| Box::new(File::from(handle)) as Box<dyn Write + Send>)
}

#[cfg(not(any(unix, windows)))]
pub(super) fn duplicate_stderr() -> io::Result<Box<dyn Write + Send>> {
    Ok(Box::new(std::io::stderr()))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
