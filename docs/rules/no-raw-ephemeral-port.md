# `no-raw-ephemeral-port`

Bans raw ephemeral port 0 socket binds and Node `listen(0)` calls so tests
cannot occupy a deterministic runner port slice.

## Why and when

Use this rule when test or service runners allocate ports from a controlled
range and raw OS-selected ports would make parallel execution nondeterministic.

## Default include

When `include` is omitted, the rule checks these path globs:

- `**/*.bash`
- `**/*.cjs`
- `**/*.cs`
- `**/*.cts`
- `**/*.js`
- `**/*.jsx`
- `**/*.mjs`
- `**/*.mts`
- `**/*.py`
- `**/*.rs`
- `**/*.sh`
- `**/*.swift`
- `**/*.ts`
- `**/*.tsx`
- `**/*.yaml`
- `**/*.yml`
- `**/*.zsh`

## What it catches

It catches literal port `0` binds in supported Python, shell, YAML, JavaScript,
and TypeScript forms, including Node `listen(0)`, `{ port: 0 }`, and
`Bun.serve({ port: 0 })`. For `Bun.serve`, the receiver is resolved by binding
to the global `Bun` (including `globalThis.Bun`, local aliases, and
destructured `serve`), so a locally shadowed `Bun` is not flagged. A
parenthesized or TypeScript-asserted callee still counts, as do static string
and no-substitution template members such as `server["listen"](0)`,
``server[`listen`](0)``, and `Bun["serve"]({ port: 0 })`. Single-assignment
local variables holding an options object or port `0` (including object
spreads) are followed within the same file for both `Bun.serve` and `.listen`.
Python tuple binds accept literal integer zero with unary `+` or `-`, including
base-prefixed zero spellings. Dynamic member names and externally supplied or
mutated variable ports are not inferred. Property assignments, compound
assignments, and update expressions such as `options.port = 3000`,
`options.port += 1`, and `options.port++` are treated as mutations of the
options object. An assignment such as `export const port = 0` is not a bind.

Native checks match Rust `TcpListener::bind` and `UdpSocket::bind` with a
host/zero tuple or ordinary string ending in `:0`, C# `new TcpListener`
with literal port zero, and Swift `.bind(host: ..., port: 0)`. Integer ports
include base-prefixed zero,
digit separators and Rust’s `0u16`. These matches
use syntax only. Type aliases, computed values and indirect calls are outside
their scope. Syntax errors elsewhere in the file leave complete calls checkable.
If parser recovery leaves a possible bind incomplete, the rule reports
`unanalyzable` alongside any definite findings.
For example, `TcpListener::bind(("localhost", 0))` is reported while
`TcpListener::bind(("localhost", allocated_port))` passes.

## Valid example

`server.listen(listenPort)` passes because an allocator supplies the port
instead of a raw literal zero.

```ts
server.listen(listenPort);
```

A production OAuth loopback redirect listener can be an intentional exception:
RFC 8252 has native-app clients listen on loopback and use the port the OS
assigns. Allow only that listener's path so test binds elsewhere still fail;
the configuration example is in the skill reference.

## Counterexample

A test binds or listens on literal port 0.

```ts
server.listen(0);
server.listen({ port: 0 });
```

```py
# bind.py
sock.bind(("127.0.0.1", 0))
```

## Related rules

[`test-no-dependency-pins`](test-no-dependency-pins.md) prevents brittle test
assertions; this rule specifically protects runner-port allocation.

An `allow` glob that matches only successfully checked files and suppresses no
raw finding produces an `unused-allow-entry` advisory by default. Remove the stale entry.
Overlapping entries are all considered used when they match a raw finding,
even when an inline suppression also applies. Partial or uncertain scopes do
not produce stale-entry advisories.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See [allow-entry hygiene](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/suppressions.md#allow-entry-hygiene).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/no-raw-ephemeral-port.md).
