# Runner tests in build-output folders

Vitest can reach a changed file through both a regular test and tests in
output folders. Its default excludes still apply to `dist`. Only a test in
`only/build` uses `isolated`, so an incomplete reverse scan must say so.

The alias `@fixture` lists an output test first, but discovery still resolves
the ordinary source file. Alternative Vitest configs compare spreading the
default exclusions with replacing them in inline and inherited projects.
