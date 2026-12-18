---
model: claude-sonnet-5-5
runs: 3
max_turns: 10
timeout_seconds: 300
allowed_tools: [Read, Glob, Grep, Skill]
plugins: [../../plugins/no-mistakes-rules]
tags: [rules, rules-dependency, priority-high]
append_system_prompt: |
  There is no repository in this environment. Put your complete answer
  in your final message.
---


review this package.json before we publish 2.0.0

```json
{
  "name": "@acme/money",
  "version": "2.0.0",
  "type": "module",
  "exports": {
    ".": {
      "types": "./dist/index.d.ts",
      "import": "./dist/index.mjs"
    }
  },
  "files": ["dist/*.js", "dist/*.d.ts"],
  "scripts": { "build": "tsup src/index.ts --format esm --dts --out-dir dist" }
}
```

tsup writes `dist/index.mjs` and `dist/index.d.ts`.
