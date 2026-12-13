# config resolve

Print the effective configuration after discovery, Next.js app resolution, and
test-plan trigger expansion.

## Declared view

The declared view returns the merged source object directly, with canonical
configuration aliases. It preserves declared values and list entries without
adding defaults, expanding paths, or materializing inherited rule settings.
A repository with no config returns `{}`. It is suitable for readers that find
rules by `rule` and `name` or compare declared entries with deep equality.

The root file is processed first, followed by fragments in sorted relative-path
order. Lists concatenate in that order; this order is part of the public contract.
Relative paths remain repository-root-relative strings. `--config <file>` selects
exactly that file, without fragments. Both views print compact JSON and a newline.
The equivalent async Node API is `resolveConfig({ root: ".", view: "declared" })`.
