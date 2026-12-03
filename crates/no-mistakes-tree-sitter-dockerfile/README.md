# no-mistakes-tree-sitter-dockerfile

Vendored `tree-sitter` grammar for Dockerfiles used by `no-mistakes`.

- Upstream: `https://github.com/camdencheek/tree-sitter-dockerfile`
- Commit: `971acdd908568b4531b0ba28a445bf0bb720aba5`
- License: MIT (see `LICENSE`)

Vendored in-repo so `no-mistakes` can compile the generated C parser and
external scanner against the workspace's `tree-sitter` runtime without
waiting on an upstream crates.io release.

The generated parser is unchanged from the pinned commit. The scanner has
these local changes:

- Strip tabs only when scanning the terminator of a `<<-` heredoc, matching
  BuildKit. Require a complete terminator line after discarding trailing
  carriage returns. Encode delimiter code points as UTF-8 for storage and
  comparison.
- Store heredoc markers in a bounded queue owned by the scanner. Enqueue,
  restore, and dequeue no longer allocate. Scanner creation uses one
  zero-initialized allocation, and callbacks handle an unavailable scanner.
- Validate serialized state against the input length and queue limits.
  Publish the restored flags and marker count only after reading the complete
  state. An empty or invalid snapshot resets the queue.
