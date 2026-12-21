use super::{remaining_timeout, PipeReader, ProcessTree};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub(in crate::invocation) fn receive_reader(reader: &PipeReader) -> std::io::Result<Vec<u8>> {
    receive(reader, remaining_timeout()?)
}

fn receive(reader: &PipeReader, limit: Option<Duration>) -> std::io::Result<Vec<u8>> {
    match limit {
        Some(remaining) => match reader.recv_timeout(remaining) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "no-mistakes command deadline elapsed while reading child output",
            )),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "child output reader stopped before returning output",
            )),
        },
        None => match reader.recv() {
            Ok(result) => result,
            Err(_) => Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "child output reader stopped before returning output",
            )),
        },
    }
}

pub(super) fn receive_or_terminate(
    reader: &PipeReader,
    child: &mut std::process::Child,
    process_tree: &ProcessTree,
    (started, limit): (Instant, Duration),
) -> std::io::Result<Vec<u8>> {
    match receive(reader, Some(limit.saturating_sub(started.elapsed()))) {
        Ok(bytes) => Ok(bytes),
        Err(error) => {
            let _ = process_tree.terminate(child);
            Err(error)
        }
    }
}
