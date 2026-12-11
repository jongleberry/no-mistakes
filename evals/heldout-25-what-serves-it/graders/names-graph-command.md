---
type: regex
target: last_message
match: contains
flags: i
weight: 0.5
---

(?<![\w/.@-])no-mistakes\s+(server\s+(routes|related|edges)|fetches)(?![\w-])
