# `csharp-max-lines-per-file`

## Why and when

Use this rule when C# source and tests need a reviewable physical-size budget.

## What it catches

It counts comments and blank lines in selected `.cs` files and applies the
appropriate source or test limit.

## Valid example

A selected source file at or below its configured physical-line limit passes.

```cs
class Ok { }
```

## Counterexample

```cs
class TooLong {
    int a;
    int b;
    int c;
    int d;
    int e;
}
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/csharp-max-lines-per-file.md).
