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

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/suppressions.md)
