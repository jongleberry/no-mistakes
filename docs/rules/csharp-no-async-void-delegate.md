# `csharp-no-async-void-delegate`

Flags C# `async` lambdas passed to void `Action` APIs in executable code. The default constructors
are `Command` (including `Microsoft.Maui.Controls.Command` and generic
`Command<T>`). The default method is `BeginInvokeOnMainThread`.

## Why and when

An async lambda on a void `Action` becomes an unobserved fire-and-forget
task, so exceptions never reach the caller.

## What it catches

The rule treats every delegate parameter of a configured name as void. It
cannot distinguish a `Func<Task>` overload from an `Action` overload. String
literals in a call or its delegate body keep their C# syntax, and an incomplete
call can produce an unanalyzable result. It checks named arguments, nested generic types such as
`Command<List<string>>`, and target-typed `new(...)` in typed declarations and
expression-bodied members. When the target type of `new(...)` with an async lambda
is unclear, the rule reports uncertainty instead of assuming a void delegate.

## Valid example

`new Command(() => _ = RefreshAsync())` and
`BeginInvokeOnMainThread(() => _ = RefreshAsync())` keep the delegate itself
synchronous and pass.

Counterexample: `new Command(async () => await RefreshAsync())` or
`BeginInvokeOnMainThread(async () => await RefreshAsync())`.

## Counterexample

```cs
// src/App.cs
new Command(async () => await RefreshAsync());
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/csharp-no-async-void-delegate.md).
