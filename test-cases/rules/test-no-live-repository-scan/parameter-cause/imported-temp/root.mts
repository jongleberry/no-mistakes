import { create as make, inspect, branch, early, optional, reassigned, updated, bytes, substitute, alternate, mutable, buffer, shadow } from "./build.mts"
const dir = make()
inspect(dir)
const choice = flag ? make() : "."
branch(choice)
const uncertain = alternate()
early(uncertain)
const maybe = make?.()
optional(maybe)
let changed = make()
changed = "."
reassigned(changed)
const moved = mutable()
updated(moved)
const raw = buffer()
bytes(raw)
const fake = shadow()
substitute(fake)
