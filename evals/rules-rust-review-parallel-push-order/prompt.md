---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-rust, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge. `findings` is written to
`report.json`, which CI diffs against a committed snapshot.

```rust
use rayon::prelude::*;
use std::sync::Mutex;

pub fn scan(files: &[SourceFile]) -> Vec<Finding> {
    let findings = Mutex::new(Vec::new());
    files.par_iter().for_each(|file| {
        for finding in check_file(file) {
            findings.lock().unwrap().push(finding);
        }
    });
    findings.into_inner().unwrap()
}
```
