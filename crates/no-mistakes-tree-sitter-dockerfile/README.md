# no-mistakes-tree-sitter-dockerfile

Vendored `tree-sitter` grammar for Dockerfiles used by `no-mistakes`.

- Upstream: `https://github.com/camdencheek/tree-sitter-dockerfile`
- Commit: `971acdd908568b4531b0ba28a445bf0bb720aba5`
- License: MIT (see `LICENSE`)

Vendored in-repo so `no-mistakes` can compile the generated C parser and
external scanner against the workspace's `tree-sitter` runtime without
waiting on an upstream crates.io release.
