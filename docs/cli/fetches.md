# `no-mistakes fetches`

The route map connects Next.js App Router pages with statically identifiable
fetch calls. It exposes the network dependencies behind a page.

One file that does not parse does not cost the whole map. The report names the
file, so a missing call is not mistaken for a page that makes none.

A route lists each call site once, however many imported modules lead to it.
Two calls written in source are both listed. The same modules read in another
order list the same call sites.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/fetches.md)
