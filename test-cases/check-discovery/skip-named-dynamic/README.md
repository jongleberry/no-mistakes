# skip-named-dynamic

`filesystem.skipDirectories: [gen]` and a dynamic import that no test mocks in
`web/gen/load.ts`.

| Config | What names `web/gen` | Expected |
| --- | --- | --- |
| `root.yml` | The rule's project root | Reported |
| `include.yml` | The rule's `include` | Reported |
| `outside.yml` | Nothing | Not reported |
