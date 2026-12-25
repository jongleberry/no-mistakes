# `no-mistakes react check`

React checks identify components that violate declared policies. Findings point
to the affected component and the policy it violates.

A file that cannot be read is named, because nothing in it was checked. The check
fails when that file is a target. When it is only a component that a target
renders, the check can still pass, with a warning on stderr: the target was
checked, but not what it inherits from that component.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/react-check.md)
