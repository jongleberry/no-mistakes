# Config Discovery

Configuration discovery determines which settings apply to a project. A
consistent discovery order keeps analysis reproducible when a repository
contains several applications.

Built-in skip folders such as `fixtures` and `dist` keep generated and sample
files out of analysis. A file there that analyzed code imports is real code, so
the dependency queries follow the import: a change to what it uses reaches the
importer, and an export that it uses is not reported as dead.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/discovery.md)
