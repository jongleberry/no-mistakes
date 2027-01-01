use super::reader_contains_bytes;
use std::io::{self, Cursor, ErrorKind, Read};

struct ChunkedReader<'a> {
    data: &'a [u8],
    pos: usize,
    max_chunk: usize,
}

impl Read for ChunkedReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let remaining = &self.data[self.pos..];
        let count = remaining.len().min(buf.len()).min(self.max_chunk);
        buf[..count].copy_from_slice(&remaining[..count]);
        self.pos += count;
        Ok(count)
    }
}

struct FlakyReader<'a> {
    data: &'a [u8],
    pos: usize,
    interrupt_at: Option<usize>,
    fail_with: Option<ErrorKind>,
}

impl Read for FlakyReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.interrupt_at == Some(self.pos) {
            self.interrupt_at = None;
            return Err(io::Error::new(ErrorKind::Interrupted, "interrupted"));
        }
        if let Some(kind) = self.fail_with {
            return Err(io::Error::new(kind, "boom"));
        }
        let remaining = &self.data[self.pos..];
        let count = remaining.len().min(buf.len()).min(5);
        buf[..count].copy_from_slice(&remaining[..count]);
        self.pos += count;
        Ok(count)
    }
}

#[test]
fn reader_finds_marker_split_across_two_chunks() {
    let needle = b"import.meta.vitest";
    for split in 1..needle.len() {
        let mut data = vec![b'a'; 16];
        data.extend_from_slice(needle);
        data.extend_from_slice(b"zzzz");
        let chunk_size = 16 + split;
        let reader = ChunkedReader {
            data: &data,
            pos: 0,
            max_chunk: chunk_size,
        };
        assert!(
            reader_contains_bytes(reader, needle, chunk_size).unwrap(),
            "failed for split offset {split}"
        );
    }

    let tiny = ChunkedReader {
        data: b"\xff\xfeimport.meta.vitest\xc0\xaf",
        pos: 0,
        max_chunk: 4,
    };
    assert!(reader_contains_bytes(tiny, needle, 4).unwrap());

    let partial = ChunkedReader {
        data: b"xxxxxximport.meta.vitexxxxxx",
        pos: 0,
        max_chunk: 12,
    };
    assert!(!reader_contains_bytes(partial, needle, 12).unwrap());

    assert!(!reader_contains_bytes(Cursor::new(b""), needle, 8).unwrap());
    assert!(reader_contains_bytes(Cursor::new(b""), b"", 8).unwrap());
    assert!(reader_contains_bytes(Cursor::new(b"abx"), b"x", 1).unwrap());
    assert!(!reader_contains_bytes(Cursor::new(b"abc"), b"x", 1).unwrap());
}

#[test]
fn reader_retries_interrupted_and_propagates_errors() {
    let needle = b"import.meta.vitest";
    let interrupted = FlakyReader {
        data: b"01234import.meta.vitest!",
        pos: 0,
        interrupt_at: Some(5),
        fail_with: None,
    };
    assert!(reader_contains_bytes(interrupted, needle, 5).unwrap());

    let failing = FlakyReader {
        data: b"anything",
        pos: 0,
        interrupt_at: None,
        fail_with: Some(ErrorKind::PermissionDenied),
    };
    let error = reader_contains_bytes(failing, needle, 5).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::PermissionDenied);
}
