# `no-mistakes static-call-properties`

Code often declares things by passing an object to a constructor or a function: a
setting's key, a namespace, a queue name. A tool that needs the list of them has
to find the calls and read one property of each. Text matching reads a nested
property of the same name, a commented-out call, and misses a template or a
constant, and every miss is silent. This query matches the calls the parser sees
and returns the value of each requested property as JavaScript would build the
object.

A matching call is never dropped. When one file cannot prove a value, or which
function is being called, the call is returned with the reason, so a caller can
fail instead of publishing a short list.

A `.js` file that contains JSX is not read: it is listed in `incompleteFiles` with
`parse-error`. Give the file the `.jsx` or `.tsx` extension.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/static-call-properties.md)
