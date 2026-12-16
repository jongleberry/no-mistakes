# `no-mistakes importers`

Direct importers identify the first consumers of a file. The dependents count
summarizes those consumers. An exact or wildcard package `imports` alias can
redirect to a workspace package's `exports`. The importer belongs to the file
selected by the import or require condition, even when the alias hides the
package name. Literal created-`require` aliases follow Node's runtime require
conditions and ordered array alternatives in the loader's package scope. A
proven module or URL base narrows that scope; an unproven base stays
conservative. External redirects add no workspace importer.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/importers.md)
