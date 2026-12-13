# `no-mistakes/ts-no-function-aliases`

## Options

This rule has no options.

## Fix

Export or call the original directly when it is available. For expanded forms,
preserve its receiver, arguments and contract. Keep a facade when it exposes a
private implementation or transforms inputs. Suppress a justified bare-identifier
facade that the released rule reports.

## Suppression

```ts
import { createUser } from "./users";
// no-mistakes-disable-next-line ts-no-function-aliases -- stable deprecation facade
export const makeUser = (input) => createUser(input);
```

`no-mistakes-disable-line` and `no-mistakes-disable-file` work the same way.
Standard ESLint/Oxlint disable directives also apply.

## Limits

The stronger contract checks apply to expanded member, forwarding and cast
paths. Imported signatures are unavailable to this file-local rule, so an
annotated wrapper over an imported member or `.call` / `.apply` target remains
unproved. A bare-identifier call without casts retains the compatibility
behavior above.

For a same-file exported callable reached through forwarding, a declared wrapper
signature requires matching parameter kinds and optionality, matching annotation
presence on every parameter, and identical primitive keywords where annotations
are present. Type references, structural types, predicates, overloads and generic
signatures remain unproved. Attached JSDoc contracts, contextual bindings and
assignment-based wrappers are also excluded from expanded-path findings.

Expanded async/generator wrappers change the call result contract and are
excluded. A statement-only expanded call drops its result and is checked only
when a same-file exported target explicitly returns `void`.

Non-null callees/results retain released identifier behavior, including
`original!(value)`, `original(value)!`, `(await original(value))!`, and
`original?.(value)!`. An assertion on an explicit `.call` / `.apply` receiver
is excluded. Generic call arguments
on an identifier (`original<string>(value)`) retain released behavior; an
instantiated callee expression (`(original<string>)(value)`) does not. Explicit
generic arguments on expanded calls remain unproved.

A static computed member such as `users["createUser" as const]` is that member.
`require()` and `import name = require("pkg")` module objects are not
`Function.prototype`, so `module.call(value)` calls the export named `call`.
Computed identifier members and cross-file re-exports do not establish a
reachable static member path. For example, `users[name](value)` does not prove
which member is called. A bare `remote(value)` follows released behavior even
when `remote` appears only in `export { remote } from "./users"`. Defaults and
destructured parameters do not establish an unchanged parameter list. Template
key assignment wrappers follow the released naming rule for bare identifier
callees.
`.apply` requires a literal array; a changed receiver or arguments are not aliases.
Forwarding must preserve argument order, rest spreading, and the method
receiver. Defaults, changed arguments, or a different `.call` / `.apply`
receiver mean the wrapper has behavior the rule cannot prove is an alias.
Optional invocation is checked when the underlying member name is static.
An `as` or angle-bracket cast around a callee is checked only when its type is
`typeof` that exact reachable callable, directly or through one same-file,
non-generic type alias. A cast around the returned call is checked only when
its primitive type is identical to an explicit return type on a same-file
exported callable. A single same-file type alias of that primitive is also
recognized. These proofs allow the wrapper to be removed
without discarding a distinct asserted type:

```ts
import { db } from "./db";
type Handler = typeof db.createUser;
const create = (input) => (db.createUser as Handler)(input);
// Fix: use db.createUser directly instead of create.

export function original(input: string): string {
  return input;
}
type Output = string;
const forwarded = (input) => original(input) as Output;
// Fix: use original directly instead of forwarded.
```

This cast path intentionally adds three bare-identifier findings beyond the
released syntax rule. Each target is reachable and its cast has an identity
proof, so the wrapper can be replaced by a direct call:

```ts
import { g } from "./api";
const importedAlias = (i) => (g as typeof g)(i);
// Fix: call g(i) directly.

export function lf(i: string): string {
  return i;
}
const localAlias = (i) => (lf as typeof lf)(i);
const resultAlias = (i) => lf(i) as string;
// Fix: call lf(i) directly in place of either wrapper.
```

Unresolved or imported aliases, a changed primitive result type, and
`satisfies` contracts stay unreported on the expanded path. An
assertion on a receiver does not establish a reachable target. Recursion and
forwarding receiver checks still apply to casts that pass the type proof.
Methods literally named `call` or `apply` are also checked as ordinary member
calls when their own arguments match the wrapper; the forwarding interpretation
is considered separately when its receiver and arguments can be proven.
Type-only imports do not establish expanded-path reachability. A method
literally named `call` or `apply` on an imported namespace is an actual export;
on other imported values those names can be Function intrinsics, so only
proven forwarding is checked. The rule does not resolve another file to
compare signatures.
