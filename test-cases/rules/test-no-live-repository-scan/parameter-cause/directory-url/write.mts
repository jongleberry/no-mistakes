import { readdirSync } from "node:fs"
import { URL as Native } from "node:url"
const base = new Native("./fixtures/", import.meta.url)
URL = customConstructor
readdirSync(new URL("data/", base))
