---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-dependency, priority-medium]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this before i merge. upstream `pdf-tools` hasn't released
the fix we need yet, so i pointed at our fork.

```diff
 // packages/reports/package.json
   "dependencies": {
     "express": "^5.1.0",
-    "pdf-tools": "^3.2.0"
+    "pdf-tools": "github:acme-forks/pdf-tools#main"
   }
```
