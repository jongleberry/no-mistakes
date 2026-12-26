# `csharp-no-async-void-delegate`

Flags C# `async` lambdas passed to void `Action` APIs in executable code. The default constructors
are `Command` (including `Microsoft.Maui.Controls.Command` and generic
`Command<T>`). The default method is `BeginInvokeOnMainThread`.

## Why and when

An async lambda on a void `Action` becomes an unobserved fire-and-forget
task, so exceptions never reach the caller.

## What it catches

The rule treats **every delegate parameter of a configured name as void**.
It checks direct async lambdas and anonymous methods in any argument position.
It does not resolve overloads or infer parameter types. For example, configuring
`Dispatch(Action before, Func<Task> after)` also flags the second argument in
`Dispatch(() => {}, async () => await SaveAsync())`. Leave mixed APIs out of
the configured names, or suppress a verified task-returning call on its line.

It checks named arguments, nested generic types such as
`Command<List<string>>`, and target-typed `new(...)` in typed declarations and
expression-bodied members. When the target type of `new(...)` with an async lambda
is unclear, the rule reports uncertainty instead of assuming a void delegate.

## Valid example

`new Command(() => _ = RefreshAsync())` and
`BeginInvokeOnMainThread(() => _ = RefreshAsync())` keep the delegate itself
synchronous and pass.

```yaml
rules:
  - rule: csharp-no-async-void-delegate
    scope: repository
    include:
      - "src/**/*.cs"
```

Counterexample: `new Command(async () => await RefreshAsync())` or
`BeginInvokeOnMainThread(async () => await RefreshAsync())`.

## Fix

Wrap the work as `() => _ = FooAsync()` so the delegate stays synchronous.

## Options and defaults

- `constructors` — type names after `new` (default `["Command"]`)
- `methods` — callee names (default `["BeginInvokeOnMainThread"]`)
- `allow` — path globs to skip
- `message` — extra hint appended to the finding

## Counterexample

```cs
// src/App.cs
new Command(async () => await RefreshAsync());
```

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

### Unanalyzable inputs

A syntax error that prevents the parser from reading a configured call follows
`options.unanalyzable`. Fix the C# syntax and rerun the check.

For `Refresh = new(async () => await LoadAsync())`, the assignment alone does
not identify the constructor. Write `new Command(...)` or another explicit type
to make the target clear. This uncertainty follows `options.unanalyzable`.

A selected file that cannot be read may hold a delegate, so it follows `options.unanalyzable`: `report` (default) fails with `cannot read source`, `advise` lists it as an advisory, and `ignore` omits it. Fix the file's permissions or type, or exclude it with `allow`. A tracked file that is deleted from the worktree is skipped. Invalid UTF-8 is decoded lossily and scanned, so an `async void` delegate next to a stray byte is still reported.

## Suppression

Findings are on the line where the call starts (`new Command(` or
`BeginInvokeOnMainThread(`), not on the lambda. Put
`// no-mistakes-disable-next-line csharp-no-async-void-delegate` above that line,
or use `no-mistakes-disable-file` for generated code. Prefer a synchronous
wrapper because suppression leaves unobserved exceptions possible.

Comments and escaped, verbatim, raw, and multiline strings are ignored.
Interpolation format clauses are string content, not comments. An interpolated
string's expression is executable C# and remains checked at its original source
line.

## Related rules

[`csharp-max-lines-per-file`](csharp-max-lines-per-file.md) is the companion
C# maintainability check; it does not alter async delegate behavior.

An `allow` glob that matches only successfully checked files and suppresses no
raw finding produces an `unused-allow-entry` advisory by default. Remove the stale entry.
Overlapping entries are all considered used when they match a raw finding,
even when an inline suppression also applies. Partial or uncertain scopes do
not produce stale-entry advisories.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See allow-entry hygiene.

With `reportUnusedAllowEntries: report` or `advise`, literal `allow` paths also
produce `unused-allow-entry` when the literal path is absent from both the
request inventory and disk, within the application's configured scope. Remove
the entry or fix its path. Existing excluded or ignored files and empty glob
matches stay silent; narrowed runs do not audit paths outside their scope.
Allow-entry hygiene applies to those literal paths.
