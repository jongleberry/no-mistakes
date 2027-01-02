import { readdirSync as list } from "node:fs"
import { URL as Address } from "node:url"

const base = new Address("./data/", import.meta.url)
list(new URL("fixtures/", base))
list(new URL("records/", base))
list(new URL("../src/", base))

const changed = new URL("./fixtures/", import.meta.url)
changed.pathname = "/"
list(new URL("records/", changed))

const exposed = new URL("./fixtures/", import.meta.url)
const alias = exposed
alias.pathname = "/"
list(new URL("records/", exposed))

function shadow(URL: typeof Address) {
  const local = new URL("./fixtures/", import.meta.url)
  list(new Address("records/", local))
}
shadow(Address)

let moved = new URL("./fixtures/", import.meta.url)
moved = new URL("./data/", import.meta.url)
list(new URL("records/", moved))
const choice = flag ? new URL("./", import.meta.url) : moved
list(new URL("records/", choice))
list(new URL("records/", options?.base))
const file = new URL("./fixtures", import.meta.url)
list(new URL("records/", file))
const publicBase = new URL("./fixtures/", import.meta.url)
export { publicBase }
list(new URL("records/", publicBase))
const shared = new URL("./fixtures/", import.meta.url)
new Custom("names", shared)
list(new URL("records/", shared))
