# Suppression hygiene

A suppression can outlive the problem it was written for. Diagnostics
distinguish unused exceptions from directives that name an unknown or inactive
rule.

An allow entry is used when its selector matches a finding before filtering.
If several exceptions cover the same finding, each counts as used. An unused
entry can signal that a previous exception is safe to remove.

That conclusion depends on coverage. A run that checks only one file under
an allowed directory cannot establish whether another file still needs the
exception. Silence after a partial run leaves that question open.

A suppression and the audit that judges it must agree on what a comment is.
Both read the comments of a file through its language's grammar, once per run.
Otherwise a quote in ordinary text could switch a working exception off without
a word, or a comment that never worked could look like a valid exception. A
comment that names a rule but stands where it cannot apply is therefore
reported instead of ignored.

Three cases still have that weakness, because `check` reads them line by line:
file types without a grammar here, files that do not parse, and suppression in
MDX. The usage reference lists the languages and says which form is safe there.

ESLint rules in the companion plugin share the comment keywords. The audit
leaves their comments to ESLint, which is the only tool that knows whether they
are used. ESLint also accepts a list of names and skips those it does not know,
so a typo in a list would go unnoticed in both tools. The audit therefore looks
at every name of a list, not only at the first.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/suppressions.md)
