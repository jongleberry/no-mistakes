# `no-mistakes react analyze`

The report identifies components that render children, fetch data or read
context. These traits reveal which responsibilities a change may affect.

Constructing a class runs its instance initializers and constructor. A call to
a method such as `new Panel().render()` also counts requests made by that method.
An unresolved render call leaves the report incomplete.

A file that cannot be read is named, so absent traits are not mistaken for
components that have none.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/react-analyze.md)
