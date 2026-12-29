# `no-mistakes fetches`

The route map connects Next.js App Router pages with statically identifiable
fetch calls. It exposes the network dependencies behind a page.

A page that calls a helper from `const { load } = await import("./data")`
includes the requests from that module. A renamed binding works too. A
same-named variable in another scope does not make the helper live.

A page that renders a React lazy component includes calls in the component's
module when the loader names a fixed import. The lazy declaration can live in
a separate module. When that module exports several lazy components, a page
picks up calls from the ones it renders, including a tag such as
`<Components.Chart />` bound to a namespace import. Calls using distinct local or
imported string constants keep their individual paths, so they no longer
appear together as duplicates of an unknown URL.

One file that does not parse does not cost the whole map. The report names the
file, so a missing call is not mistaken for a page that makes none.

A route lists each call site once for each side it runs on, however many
imported modules lead to it. A `"use client"` or `"use server"` file runs on
one side, so a page and a client component that both import it list that call
once. A file with no directive runs on the side that imports it. When both a
page and a client component import that file, the call is listed twice, once
for each side. Two calls written in source are both listed. The order in which
routes are analyzed does not change the list.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/fetches.md)
