---
section: migration
---

### Readable errors

The text of some messages changes. Fields, reason codes, findings and exit codes
stay as they were, so only a script that compares message text needs an update.

- **Syntax errors in TypeScript and JavaScript files** no longer print the parser's
  internal value. They give the line and column, the parser's message, and in
  parentheses the other places it names and its advice:
  `src/broken.ts:2:14: syntax error: Unexpected token`. In an error of a command, the
  path is relative to the repository root. Where a field next to the text names the
  file, the text starts at the position: `2:14: syntax error: Unexpected token`.
  This changes these texts in JSON, YAML and Node results:
  - `incompleteFiles[].message` of every query and report that has it;
  - `incomplete[].message` of `check`, and the `message` of a finding or advisory that
    quotes a syntax error;
  - `unanalyzed[].reason` of `symbols --mode signature-impact`;
  - `files[].parseError` of the DynamoDB report, for a TypeScript or JavaScript file;
  - `diagnostics[].message` of the Node TypeScript module report, where `kind` is
    `parseError`;
  - the message of the error with which a Node call rejects.
- **Config errors** name the field that is wrong and what it accepts, also for an
  option with more than one form, such as `queues.factories` or the `roots` and
  `targets` of `forbidden-calls`. They printed internal type names such as
  `untagged enum Root` before. The same configs are valid as before.
- **Human and Markdown output of `check`** shows the location of a finding once, and
  keeps `::` inside a line as written, so `127.0.0.1::5432` can be copied. Where the
  message gives a column, the location now has it: `benchmarks/orders.sql:1:1`, not
  `benchmarks/orders.sql:1 benchmarks/orders.sql:1:1:`. A script that reads
  `file:line` from these lines has to accept `file:line:column` too. JSON and YAML
  messages keep the location in front.

Disable comments match by rule and line, and baseline rows with a current
fingerprint do not depend on the message, so both keep working. A row from before
fingerprints left out the message becomes stale when its advisory quotes a syntax
error; `no-mistakes check --write-baseline` updates it.

The saved examples show [config errors](../../test-cases/check-output/option-errors),
[a syntax error](../../test-cases/check-output/syntax-errors) and
[locations](../../test-cases/check-output/human-locations).
