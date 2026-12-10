# `doc-consistency`

## Why and when

Use this rule when a repository needs a declarative documentation contract that
cannot be expressed by link reachability alone. Literal text checks keep
required phrases present and stale phrases absent. Scoped regex bans keep
pinned values, such as release pins, out of living documents and name the file
that should own them.

## What it catches

It requires configured files, headings, and substrings, and rejects configured
stale substrings in selected documentation. Each `bannedPatterns` entry rejects
non-empty regex matches on the files its globs select.

## Valid example

A matching document contains every required heading and text, none of the
banned text, and no configured pin.

```md
# Guide

## Install

Install the CLI
```

## Counterexample

A README that omits the install section, a living doc that says `legacy API`,
or `docs/living.md` containing `PIN-777` fails. `PIN-999` in a file outside
`docs/**/*.md` does not match that glob. `a*|QQ`, `QQ|a*`, and `(?m)^` are
configuration errors because they can match the empty string. `a+` is not.

Fix: add the required file, heading, or substring, and remove the banned text.
For a regex hit, delete the match or move it to the owner file named in
`message`, and narrow `files` so the pattern does not cover that owner. Do not
suppress a pin that still belongs in the living document.

```md
# Title
# Duplicate
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/doc-consistency.md).
