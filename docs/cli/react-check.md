# `no-mistakes react check`

React checks identify components that violate declared policies. Findings point
to the affected component and the policy it violates.

A file that cannot be read is named, because nothing in it was checked. The check
fails when that file is a target. It also fails when a target without a violation
renders a component from that file, directly or through other components: the
`fetch` could be there, so a pass would be a guess. A target that already has a
violation is judged, and the check reports it as usual.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/react-check.md)
