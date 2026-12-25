# `no-mistakes react check`

React checks identify components that violate declared policies. Findings point
to the affected component and the policy it violates.

A file that cannot be read is named, because nothing in it was checked. The check
fails when that file is a target. It also fails when a component without a
violation renders a component from that file, directly or through other
components: the `fetch` could be there, so passing that component would be a
guess. A component that already has a violation is judged, and the check reports
it as usual. A file that exports one component with a violation and one that
could not be judged exits 2.

A child is followed when it is declared in the same file, exported or not, or
imported, also through `lazy` or `dynamic` around an `import()` with a fixed path.
Some forms are not followed. A file behind one of them is not named, and the check
can still pass. The [`assert-no-fetch` rule page](../rules/assert-no-fetch.md)
lists them.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/react-check.md)
