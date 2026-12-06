//! OS-neutral stderr duplication for non-blocking diagnostic output.

use std::io::{self, Write};

#[cfg(any(unix, windows))]
type DuplicatedStderrInner = std::fs::File;

#[cfg(not(any(unix, windows)))]
type DuplicatedStderrInner = std::io::Stderr;

/// Owned handle/descriptor writing to the process stderr without taking Rust's global stderr lock.
pub struct DuplicatedStderr(DuplicatedStderrInner);

impl Write for DuplicatedStderr {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }

    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.0.write_all(buf)
    }
}

/// Duplicate the standard error descriptor or handle when supported by the host OS.
#[cfg(unix)]
pub fn duplicate_stderr() -> io::Result<DuplicatedStderr> {
    use std::os::fd::AsFd;
    // Duplicating the descriptor does not change its shared file status flags.
    // File writes also avoid holding Rust's global stderr mutex while blocked.
    std::io::stderr()
        .as_fd()
        .try_clone_to_owned()
        .map(std::fs::File::from)
        .map(DuplicatedStderr)
}

/// Duplicate the standard error descriptor or handle when supported by the host OS.
#[cfg(windows)]
pub fn duplicate_stderr() -> io::Result<DuplicatedStderr> {
    use std::os::windows::io::AsHandle;
    std::io::stderr()
        .as_handle()
        .try_clone_to_owned()
        .map(std::fs::File::from)
        .map(DuplicatedStderr)
}

/// Duplicate the standard error descriptor or handle when supported by the host OS.
#[cfg(not(any(unix, windows)))]
pub fn duplicate_stderr() -> io::Result<DuplicatedStderr> {
    Ok(DuplicatedStderr(std::io::stderr()))
}

#[cfg(test)]
mod tests;
